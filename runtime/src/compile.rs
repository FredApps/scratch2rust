//! Arrays do SB2 -> instruções lineares (sem reinterpretar JSON a cada quadro).
use crate::value::Val;
use serde_json::Value as J;
use std::{collections::HashMap, rc::Rc};

#[derive(Clone, Copy)]
pub struct Ref { pub global: bool, pub idx: usize }

pub enum Expr { Lit(Val), Var(Ref), List(Ref), Param(usize), Op(Rc<str>, Box<[Expr]>) }

pub enum Ins {
    Cmd(Rc<str>, Box<[Expr]>),
    Jmp(usize),
    JmpFalse(Expr, usize),
    Yield,
    Repeat(Expr, usize),
    Next(usize),
    WaitUntil(Expr),
    Call(Rc<str>, Box<[Expr]>),
}

#[derive(Clone)]
pub struct Proc { pub code: Rc<[Ins]>, pub warp: bool }

/// Tabelas de nomes de um alvo (ator ou palco).
pub struct Scope<'a> {
    pub vars: &'a mut Vec<(String, Val)>,
    pub lists: &'a mut Vec<(String, Vec<Val>)>,
    pub gvars: Option<&'a mut Vec<(String, Val)>>,
    pub glists: Option<&'a mut Vec<(String, Vec<Val>)>>,
    pub params: HashMap<String, usize>,
}

fn find<T: Default>(local: &mut Vec<(String, T)>, global: &mut Option<&mut Vec<(String, T)>>, name: &str) -> Ref {
    if let Some(idx) = local.iter().position(|v| v.0 == name) { return Ref { global: global.is_none(), idx }; }
    let is_global = global.is_some();
    let table = match global { Some(g) => &mut **g, None => local };
    let idx = table.iter().position(|v| v.0 == name).unwrap_or_else(|| { table.push((name.into(), T::default())); table.len() - 1 });
    Ref { global: is_global || global.is_none(), idx }
}

impl Default for Val { fn default() -> Self { Val::N(0.) } }

fn name_of(v: &J) -> String { v.as_str().map(String::from).unwrap_or_else(|| v.to_string()) }

pub fn expr(e: &J, s: &mut Scope) -> Expr {
    let Some(a) = e.as_array() else { return Expr::Lit(Val::from_json(e)) };
    let op = a.first().and_then(J::as_str).unwrap_or("");
    let var = |s: &mut Scope, n: &J| find(s.vars, &mut s.gvars, &name_of(n));
    let list = |s: &mut Scope, n: &J| find(s.lists, &mut s.glists, &name_of(n));
    match op {
        "readVariable" => Expr::Var(var(s, &a[1])),
        "contentsOfList:" => Expr::List(list(s, &a[1])),
        "getParam" => s.params.get(&name_of(&a[1])).map(|i| Expr::Param(*i)).unwrap_or(Expr::Lit(Val::N(0.))),
        "__ext" => {
            let mut args = vec![Expr::Lit(Val::s(name_of(&a[1])))];
            for (k, v) in a[2].as_object().into_iter().flatten() { args.push(Expr::Lit(Val::s(k))); args.push(expr(v, s)); }
            Expr::Op(op.into(), args.into())
        }
        _ => {
            // blocos de lista recebem o índice da lista como referência, não como texto
            let list_arg = match op {
                "append:toList:" => Some(2), "deleteLine:ofList:" | "setLine:ofList:to:" | "getLine:ofList:" | "itemNum" => Some(2),
                "insert:at:ofList:" => Some(3), "lineCountOfList:" | "list:contains:" | "deleteAll" | "showList:" | "hideList:" => Some(1), _ => None };
            let var_arg = matches!(op, "setVar:to:" | "changeVar:by:" | "showVariable:" | "hideVariable:").then_some(1);
            let args: Vec<Expr> = a.iter().enumerate().skip(1).map(|(i, x)| {
                if Some(i) == list_arg { Expr::List(list(s, x)) }
                else if Some(i) == var_arg { Expr::Var(var(s, x)) }
                else { expr(x, s) }
            }).collect();
            Expr::Op(op.into(), args.into())
        }
    }
}

pub fn block(list: &J, s: &mut Scope, out: &mut Vec<Ins>) {
    for b in list.as_array().into_iter().flatten() {
        let op = b[0].as_str().unwrap_or("");
        let here = out.len();
        match op {
            "doForever" => { block(&b[1], s, out); out.push(Ins::Yield); out.push(Ins::Jmp(here)); }
            "doRepeat" => {
                out.push(Ins::Jmp(0));
                block(&b[2], s, out);
                out.push(Ins::Yield);
                out.push(Ins::Next(here + 1));
                out[here] = Ins::Repeat(expr(&b[1], s), out.len());
            }
            "doUntil" | "doWhile" => {
                out.push(Ins::Jmp(0));
                block(&b[2], s, out);
                out.push(Ins::Yield);
                out.push(Ins::Jmp(here));
                let mut c = expr(&b[1], s);
                if op == "doUntil" { c = Expr::Op("not".into(), Box::new([c])); }
                out[here] = Ins::JmpFalse(c, out.len());
            }
            "doIf" => {
                out.push(Ins::Jmp(0));
                block(&b[2], s, out);
                out[here] = Ins::JmpFalse(expr(&b[1], s), out.len());
            }
            "doIfElse" => {
                out.push(Ins::Jmp(0));
                block(&b[2], s, out);
                let skip = out.len();
                out.push(Ins::Jmp(0));
                out[here] = Ins::JmpFalse(expr(&b[1], s), out.len());
                block(&b[3], s, out);
                out[skip] = Ins::Jmp(out.len());
            }
            "doWaitUntil" => out.push(Ins::WaitUntil(expr(&b[1], s))),
            "call" => {
                let args: Vec<Expr> = b.as_array().unwrap().iter().skip(2).map(|x| expr(x, s)).collect();
                out.push(Ins::Call(name_of(&b[1]).into(), args.into()));
            }
            _ => { if let Expr::Op(n, a) = expr(b, s) { out.push(Ins::Cmd(n, a)) } }
        }
    }
}
