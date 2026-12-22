//! Extensões personalizadas (TurboWarp/PenguinMod) no motor QuickJS, sem WebView.
//! Só entra no executável quando o projeto usa extensões (feature "ext").
use crate::value::Val;

#[cfg(not(feature = "ext"))]
pub struct Ext;
#[cfg(not(feature = "ext"))]
impl Ext {
    pub fn new(_: &[(&str, &[u8])]) -> Ext { Ext }
    pub fn call(&mut self, _: &str, _: &[(String, Val)]) -> Option<Val> { None }
}

#[cfg(feature = "ext")]
const SHIM: &str = r#"
var __ext = {}, console = {log(){}, info(){}, warn(){}, error(){}};
const names = new Proxy({}, {get: (_, k) => String(k).toLowerCase()});
var Scratch = {
  BlockType: names, ArgumentType: names, TargetType: names,
  Cast: {
    toNumber: v => Number(v) || 0, toString: v => String(v),
    toBoolean: v => typeof v === 'string' ? !['', '0', 'false'].includes(v.toLowerCase()) : !!v,
    compare: (a, b) => { const x = Number(a), y = Number(b); return isNaN(x) || isNaN(y) ? String(a).toLowerCase().localeCompare(String(b).toLowerCase()) : x - y; }
  },
  translate: s => typeof s === 'string' ? s : s.default,
  vm: { runtime: { on(){}, emit(){} } },
  extensions: { unsandboxed: true, register(o) { __ext[o.getInfo().id] = o; } }
};
Scratch.translate.setup = () => {};
function __call(opcode, json) {
  const cut = opcode.indexOf('_'), o = __ext[opcode.slice(0, cut)], name = opcode.slice(cut + 1);
  if (!o) return null;
  const info = o.getInfo().blocks.find(b => b && b.opcode === name);
  const fn = o[(info && info.func) || name];
  if (!fn) return null;
  const r = fn.call(o, JSON.parse(json), {});
  if (r && typeof r.then === 'function') return null;
  return JSON.stringify(r === undefined ? '' : r);
}
"#;

#[cfg(feature = "ext")]
pub struct Ext { ctx: rquickjs::Context, _rt: rquickjs::Runtime }
#[cfg(feature = "ext")]
impl Ext {
    pub fn new(sources: &[(&str, &[u8])]) -> Ext {
        let rt = rquickjs::Runtime::new().expect("QuickJS");
        rt.set_memory_limit(128 * 1024 * 1024);
        let ctx = rquickjs::Context::full(&rt).expect("QuickJS");
        ctx.with(|c| {
            c.eval::<(), _>(SHIM).expect("shim");
            for (name, src) in sources {
                if c.eval::<(), _>(*src).is_err() { eprintln!("Extensão {name} usa recursos de navegador sem suporte: {:?}", c.catch()); }
            }
        });
        Ext { ctx, _rt: rt }
    }
    pub fn call(&mut self, opcode: &str, args: &[(String, Val)]) -> Option<Val> {
        let map: serde_json::Map<String, serde_json::Value> = args.iter().map(|(k, v)| (k.clone(), match v {
            Val::N(n) => serde_json::json!(n), Val::B(b) => serde_json::json!(b), Val::S(s) => serde_json::json!(&**s) })).collect();
        let json = serde_json::Value::Object(map).to_string();
        let out: Option<String> = self.ctx.with(|c| {
            let f: rquickjs::Function = c.globals().get("__call").ok()?;
            f.call::<_, Option<String>>((opcode, json)).ok().flatten()
        });
        out.and_then(|s| serde_json::from_str(&s).ok()).map(|v| Val::from_json(&v))
    }
}
