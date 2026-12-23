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
    // scratch-vm Cast.compare: empty/whitespace strings are NaN, not 0, and
    // the text fallback is a plain < comparison, not localeCompare.
    compare: (a, b) => {
      let x = Number(a), y = Number(b);
      if (x === 0 && typeof a === 'string' && a.trim().length === 0) x = NaN;
      if (y === 0 && typeof b === 'string' && b.trim().length === 0) y = NaN;
      if (isNaN(x) || isNaN(y)) { const s = String(a).toLowerCase(), t = String(b).toLowerCase(); return s < t ? -1 : s > t ? 1 : 0; }
      return x < y ? -1 : x > y ? 1 : 0;
    }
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
  const args = JSON.parse(json);
  // Non-finite numbers arrive tagged, since JSON cannot represent them.
  for (const k in args) { const v = args[k]; if (v && v.__nonfinite) args[k] = Number(v.__nonfinite); }
  const r = fn.call(o, args, {});
  if (r && typeof r.then === 'function') return null;
  return JSON.stringify(r === undefined ? '' : r,
    (_, v) => typeof v === 'number' && !isFinite(v) ? {__nonfinite: String(v)} : v);
}
"#;

#[cfg(feature = "ext")]
pub struct Ext { ctx: rquickjs::Context, _rt: rquickjs::Runtime, deadline: std::sync::Arc<std::sync::Mutex<std::time::Instant>> }
#[cfg(feature = "ext")]
impl Ext {
    pub fn new(sources: &[(&str, &[u8])]) -> Ext {
        let rt = rquickjs::Runtime::new().expect("QuickJS");
        rt.set_memory_limit(128 * 1024 * 1024);
        // Bound CPU time as well as memory: without an interrupt handler an
        // extension with while(true){} (in getInfo or in a block) freezes the
        // player forever. The deadline is reset before each evaluation/call.
        let deadline = std::sync::Arc::new(std::sync::Mutex::new(std::time::Instant::now() + std::time::Duration::from_secs(5)));
        let limit = deadline.clone();
        rt.set_interrupt_handler(Some(Box::new(move || {
            limit.lock().map(|d| std::time::Instant::now() > *d).unwrap_or(true)
        })));
        let ctx = rquickjs::Context::full(&rt).expect("QuickJS");
        ctx.with(|c| {
            c.eval::<(), _>(SHIM).expect("shim");
            for (name, src) in sources {
                *deadline.lock().unwrap() = std::time::Instant::now() + std::time::Duration::from_secs(5);
                if c.eval::<(), _>(*src).is_err() { eprintln!("Extensão {name} usa recursos de navegador sem suporte: {:?}", c.catch()); }
            }
        });
        Ext { ctx, _rt: rt, deadline }
    }
    pub fn call(&mut self, opcode: &str, args: &[(String, Val)]) -> Option<Val> {
        *self.deadline.lock().unwrap() = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let map: serde_json::Map<String, serde_json::Value> = args.iter().map(|(k, v)| (k.clone(), match v {
            // JSON has no Infinity/NaN: json!(n) would silently become null.
            Val::N(n) if !n.is_finite() => serde_json::json!({"__nonfinite": if n.is_nan() { "NaN" } else if *n > 0. { "Infinity" } else { "-Infinity" }}),
            Val::N(n) => serde_json::json!(n), Val::B(b) => serde_json::json!(b), Val::S(s) => serde_json::json!(&**s) })).collect();
        let json = serde_json::Value::Object(map).to_string();
        let out: Option<String> = self.ctx.with(|c| {
            let f: rquickjs::Function = c.globals().get("__call").ok()?;
            f.call::<_, Option<String>>((opcode, json)).ok().flatten()
        });
        out.and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()).map(|v| match v.get("__nonfinite").and_then(|t| t.as_str()) {
            Some("Infinity") => Val::N(f64::INFINITY),
            Some("-Infinity") => Val::N(f64::NEG_INFINITY),
            Some("NaN") => Val::N(f64::NAN),
            _ => Val::from_json(&v),
        })
    }
}
