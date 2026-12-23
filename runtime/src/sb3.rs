//! SB3 / TurboWarp / PMP -> formato de arrays do SB2, que o compilador executa.
use serde_json::{json, Map, Value as J};
use std::collections::HashSet;

/// (opcode SB3, nome interno, entradas/campos na ordem; "*" marca substack)
const TABLE: &[(&str, &str, &str)] = &[
    ("motion_movesteps","forward:","STEPS"),("motion_turnright","turnRight:","DEGREES"),("motion_turnleft","turnLeft:","DEGREES"),
    ("motion_pointindirection","heading:","DIRECTION"),("motion_pointtowards","pointTowards:","TOWARDS"),("motion_gotoxy","gotoX:y:","X Y"),
    ("motion_goto","gotoSpriteOrMouse:","TO"),("motion_glidesecstoxy","glideSecs:toX:y:elapsed:from:","SECS X Y"),("motion_glideto","glideTo","SECS TO"),
    ("motion_changexby","changeXposBy:","DX"),("motion_setx","xpos:","X"),("motion_changeyby","changeYposBy:","DY"),("motion_sety","ypos:","Y"),
    ("motion_ifonedgebounce","bounceOffEdge",""),("motion_setrotationstyle","setRotationStyle","STYLE"),
    ("motion_xposition","xpos",""),("motion_yposition","ypos",""),("motion_direction","heading",""),
    ("looks_sayforsecs","say:duration:elapsed:from:","MESSAGE SECS"),("looks_say","say:","MESSAGE"),
    ("looks_thinkforsecs","think:duration:elapsed:from:","MESSAGE SECS"),("looks_think","think:","MESSAGE"),
    ("looks_show","show",""),("looks_hide","hide",""),("looks_switchcostumeto","lookLike:","COSTUME"),("looks_nextcostume","nextCostume",""),
    ("looks_switchbackdropto","startScene","BACKDROP"),("looks_switchbackdroptoandwait","startSceneAndWait","BACKDROP"),("looks_nextbackdrop","nextScene",""),
    ("looks_changeeffectby","changeGraphicEffect:by:","EFFECT CHANGE"),("looks_seteffectto","setGraphicEffect:to:","EFFECT VALUE"),("looks_cleargraphiceffects","filterReset",""),
    ("looks_changesizeby","changeSizeBy:","CHANGE"),("looks_setsizeto","setSizeTo:","SIZE"),("looks_size","scale",""),
    ("looks_costumenumbername","costumeInfo","NUMBER_NAME"),("looks_backdropnumbername","backdropInfo","NUMBER_NAME"),
    ("looks_gotofrontback","goFrontBack","FRONT_BACK"),("looks_goforwardbackwardlayers","goLayers","FORWARD_BACKWARD NUM"),
    ("sound_play","playSound:","SOUND_MENU"),("sound_playuntildone","doPlaySoundAndWait","SOUND_MENU"),("sound_stopallsounds","stopAllSounds",""),
    ("sound_changevolumeby","changeVolumeBy:","VOLUME"),("sound_setvolumeto","setVolumeTo:","VOLUME"),("sound_volume","volume",""),
    ("sound_changeeffectby","changeSoundEffect","EFFECT VALUE"),("sound_seteffectto","setSoundEffect","EFFECT VALUE"),("sound_cleareffects","clearSoundEffects",""),
    ("event_broadcast","broadcast:","BROADCAST_INPUT"),("event_broadcastandwait","doBroadcastAndWait","BROADCAST_INPUT"),
    ("control_wait","wait:elapsed:from:","DURATION"),("control_repeat","doRepeat","TIMES *SUBSTACK"),("control_forever","doForever","*SUBSTACK"),
    ("control_if","doIf","CONDITION *SUBSTACK"),("control_if_else","doIfElse","CONDITION *SUBSTACK *SUBSTACK2"),
    ("control_wait_until","doWaitUntil","CONDITION"),("control_repeat_until","doUntil","CONDITION *SUBSTACK"),("control_while","doWhile","CONDITION *SUBSTACK"),
    ("control_stop","stopScripts","STOP_OPTION"),("control_create_clone_of","createCloneOf","CLONE_OPTION"),("control_delete_this_clone","deleteClone",""),
    ("sensing_touchingobject","touching:","TOUCHINGOBJECTMENU"),("sensing_touchingcolor","touchingColor:","COLOR"),("sensing_coloristouchingcolor","color:sees:","COLOR COLOR2"),
    ("sensing_distanceto","distanceTo:","DISTANCETOMENU"),("sensing_askandwait","doAsk","QUESTION"),("sensing_answer","answer",""),
    ("sensing_keypressed","keyPressed:","KEY_OPTION"),("sensing_mousedown","mousePressed",""),("sensing_mousex","mouseX",""),("sensing_mousey","mouseY",""),
    ("sensing_loudness","soundLevel",""),("sensing_timer","timer",""),("sensing_resettimer","timerReset",""),("sensing_of","getAttribute:of:","PROPERTY OBJECT"),
    ("sensing_current","timeAndDate","CURRENTMENU"),("sensing_dayssince2000","timestamp",""),("sensing_username","getUserName",""),("sensing_setdragmode","noop",""),
    ("operator_add","+","NUM1 NUM2"),("operator_subtract","-","NUM1 NUM2"),("operator_multiply","*","NUM1 NUM2"),("operator_divide","/","NUM1 NUM2"),
    ("operator_random","randomFrom:to:","FROM TO"),("operator_lt","<","OPERAND1 OPERAND2"),("operator_equals","=","OPERAND1 OPERAND2"),("operator_gt",">","OPERAND1 OPERAND2"),
    ("operator_and","&","OPERAND1 OPERAND2"),("operator_or","|","OPERAND1 OPERAND2"),("operator_not","not","OPERAND"),
    ("operator_join","concatenate:with:","STRING1 STRING2"),("operator_letter_of","letter:of:","LETTER STRING"),("operator_length","stringLength:","STRING"),
    ("operator_contains","contains:","STRING1 STRING2"),("operator_mod","%","NUM1 NUM2"),("operator_round","rounded","NUM"),("operator_mathop","computeFunction:of:","OPERATOR NUM"),
    ("data_setvariableto","setVar:to:","VARIABLE VALUE"),("data_changevariableby","changeVar:by:","VARIABLE VALUE"),
    ("data_showvariable","showVariable:","VARIABLE"),("data_hidevariable","hideVariable:","VARIABLE"),
    ("data_addtolist","append:toList:","ITEM LIST"),("data_deleteoflist","deleteLine:ofList:","INDEX LIST"),("data_deletealloflist","deleteAll","LIST"),
    ("data_insertatlist","insert:at:ofList:","ITEM INDEX LIST"),("data_replaceitemoflist","setLine:ofList:to:","INDEX LIST ITEM"),
    ("data_itemoflist","getLine:ofList:","INDEX LIST"),("data_itemnumoflist","itemNum","ITEM LIST"),("data_lengthoflist","lineCountOfList:","LIST"),
    ("data_listcontainsitem","list:contains:","LIST ITEM"),("data_showlist","showList:","LIST"),("data_hidelist","hideList:","LIST"),
    ("music_playDrumForBeats","playDrum","DRUM BEATS"),("music_midiPlayDrumForBeats","drum:duration:elapsed:from:","DRUM BEATS"),
    ("music_playNoteForBeats","noteOn:duration:elapsed:from:","NOTE BEATS"),("music_setInstrument","instrument:","INSTRUMENT"),
    ("music_midiSetInstrument","midiInstrument:","INSTRUMENT"),("music_restForBeats","rest:elapsed:from:","BEATS"),
    ("music_setTempo","setTempoTo:","TEMPO"),("music_changeTempo","changeTempoBy:","TEMPO"),("music_getTempo","tempo",""),
    ("pen_clear","clearPenTrails",""),("pen_stamp","stampCostume",""),("pen_penDown","putPenDown",""),("pen_penUp","putPenUp",""),
    ("pen_setPenColorToColor","penColor:","COLOR"),("pen_changePenSizeBy","changePenSizeBy:","SIZE"),("pen_setPenSizeTo","penSize:","SIZE"),
    ("pen_setPenColorParamTo","setPenParam","COLOR_PARAM VALUE"),("pen_changePenColorParamBy","changePenParam","COLOR_PARAM VALUE"),
];

fn field(b: &J, n: &str) -> J { b["fields"][n][0].clone() }

/// Guards against hostile block graphs. In a valid project every block has
/// exactly one parent, so a second visit to the same id means the graph is
/// cyclic or shared: following it again would recurse forever (cycle) or
/// expand exponentially (one block referenced from two inputs, doubling at
/// each level). Depth and node budgets are backstops for deep acyclic graphs.
#[derive(Default)]
struct Guard { seen: HashSet<String>, depth: usize, nodes: usize }
impl Guard {
    fn enter(&mut self, id: &str) -> bool {
        self.nodes += 1;
        self.nodes <= 500_000 && self.seen.insert(id.to_string())
    }
}

fn input(blocks: &J, b: &J, name: &str, g: &mut Guard) -> J {
    if !b["fields"][name].is_null() { return field(b, name); }
    let inp = &b["inputs"][name];
    match &inp[1] {
        J::String(id) => expr(blocks, id, g),
        J::Array(p) => primitive(p),
        _ => J::Null,
    }
}
fn primitive(p: &[J]) -> J {
    match p.first().and_then(J::as_i64) {
        Some(12) => json!(["readVariable", p.get(1).cloned().unwrap_or(J::Null)]),
        Some(13) => json!(["contentsOfList:", p.get(1).cloned().unwrap_or(J::Null)]),
        _ => p.get(1).cloned().unwrap_or(J::Null),
    }
}
fn expr(blocks: &J, id: &str, g: &mut Guard) -> J {
    if g.depth >= 512 || !g.enter(id) { return J::Null; }
    g.depth += 1;
    let b = &blocks[id];
    let out = if let Some(p) = b.as_array() { primitive(p) }
    // blocos-menu (sombra): o valor é o único campo
    else if b["shadow"].as_bool() == Some(true) && b["fields"].as_object().is_some_and(|m| !m.is_empty()) {
        b["fields"].as_object().and_then(|m| m.values().next()).map(|f| f[0].clone()).unwrap_or(J::Null)
    } else {
        match b["opcode"].as_str().unwrap_or("") {
            "argument_reporter_string_number" | "argument_reporter_boolean" => json!(["getParam", field(b, "VALUE")]),
            "data_variable" => json!(["readVariable", field(b, "VARIABLE")]),
            "data_listcontents" => json!(["contentsOfList:", field(b, "LIST")]),
            _ => stmt(blocks, b, g),
        }
    };
    g.depth -= 1;
    out
}
fn chain<'a>(blocks: &'a J, mut id: Option<&'a str>, g: &mut Guard) -> Vec<J> {
    let mut out = vec![];
    while let Some(i) = id {
        let b = &blocks[i];
        if b.is_null() || out.len() > 100_000 || !g.enter(i) { break; }
        out.push(stmt(blocks, b, g));
        id = b["next"].as_str();
    }
    out
}
fn stmt(blocks: &J, b: &J, g: &mut Guard) -> J {
    if g.depth >= 512 { return J::Null; }
    g.depth += 1;
    let out = stmt_inner(blocks, b, g);
    g.depth -= 1;
    out
}
fn stmt_inner(blocks: &J, b: &J, g: &mut Guard) -> J {
    let op = b["opcode"].as_str().unwrap_or("");
    if op == "procedures_call" {
        let m = &b["mutation"];
        let ids: Vec<String> = serde_json::from_str(m["argumentids"].as_str().unwrap_or("[]")).unwrap_or_default();
        let mut a = vec![json!("call"), m["proccode"].clone()];
        a.extend(ids.iter().map(|i| input(blocks, b, i, g)));
        return J::Array(a);
    }
    if let Some((_, name, args)) = TABLE.iter().find(|t| t.0 == op) {
        let mut a = vec![json!(name)];
        for n in args.split_whitespace() {
            a.push(match n.strip_prefix('*') {
                Some(s) => J::Array(chain(blocks, b["inputs"][s][1].as_str(), g)),
                None => input(blocks, b, n, g),
            });
        }
        return J::Array(a);
    }
    // bloco de extensão: ["__ext", opcode, {argumento: valor}]
    let mut args = Map::new();
    for key in ["inputs", "fields"] {
        for n in b[key].as_object().into_iter().flat_map(|m| m.keys()) { args.insert(n.clone(), input(blocks, b, n, g)); }
    }
    json!(["__ext", op, args])
}

/// Converte um projeto SB3 inteiro para a estrutura do SB2.
pub fn convert(p: &J) -> J {
    let mut stage = json!({});
    let mut children = vec![];
    let mut targets: Vec<&J> = p["targets"].as_array().into_iter().flatten().collect();
    targets.sort_by_key(|t| t["layerOrder"].as_i64().unwrap_or(0));
    for t in targets {
        let blocks = &t["blocks"];
        let mut guard = Guard::default();
        let mut scripts = vec![];
        for b in blocks.as_object().into_iter().flat_map(|m| m.values()) {
            if b["topLevel"].as_bool() != Some(true) { continue; }
            let head = match b["opcode"].as_str().unwrap_or("") {
                "event_whenflagclicked" => json!(["whenGreenFlag"]),
                "event_whenbroadcastreceived" => json!(["whenIReceive", field(b, "BROADCAST_OPTION")]),
                "event_whenkeypressed" => json!(["whenKeyPressed", field(b, "KEY_OPTION")]),
                "event_whenthisspriteclicked" | "event_whenstageclicked" => json!(["whenClicked"]),
                "event_whenbackdropswitchesto" => json!(["whenSceneStarts", field(b, "BACKDROP")]),
                "control_start_as_clone" => json!(["whenCloned"]),
                "event_whengreaterthan" => json!(["whenSensorGreaterThan", field(b, "WHENGREATERTHANMENU"), input(blocks, b, "VALUE", &mut guard)]),
                "procedures_definition" => {
                    let proto = &blocks[b["inputs"]["custom_block"][1].as_str().unwrap_or("")]["mutation"];
                    let names: J = serde_json::from_str(proto["argumentnames"].as_str().unwrap_or("[]")).unwrap_or(json!([]));
                    let warp = proto["warp"] == json!("true") || proto["warp"] == json!(true);
                    json!(["procDef", proto["proccode"], names, [], warp])
                }
                _ => continue,
            };
            let mut s = vec![head];
            s.extend(chain(blocks, b["next"].as_str(), &mut guard));
            scripts.push(json!([0, 0, s]));
        }
        let costumes: Vec<J> = t["costumes"].as_array().into_iter().flatten().map(|c| json!({
            "costumeName": c["name"], "baseLayerMD5": c["md5ext"], "rotationCenterX": c["rotationCenterX"],
            "rotationCenterY": c["rotationCenterY"], "bitmapResolution": c["bitmapResolution"] })).collect();
        let sounds: Vec<J> = t["sounds"].as_array().into_iter().flatten()
            .map(|s| json!({ "soundName": s["name"], "md5": s["md5ext"] })).collect();
        let vars: Vec<J> = t["variables"].as_object().into_iter().flat_map(|m| m.values()).map(|v| json!({"name": v[0], "value": v[1]})).collect();
        let lists: Vec<J> = t["lists"].as_object().into_iter().flat_map(|m| m.values()).map(|v| json!({"listName": v[0], "contents": v[1]})).collect();
        let is_stage = t["isStage"].as_bool() == Some(true);
        let obj = json!({
            "objName": if is_stage { json!("Stage") } else { t["name"].clone() },
            "scratchX": t["x"], "scratchY": t["y"], "scale": t["size"].as_f64().unwrap_or(100.) / 100.,
            "visible": t["visible"], "currentCostumeIndex": t["currentCostume"], "direction": t["direction"],
            "rotationStyle": match t["rotationStyle"].as_str() { Some("left-right") => "leftRight", Some("don't rotate") => "none", _ => "normal" },
            "costumes": costumes, "sounds": sounds, "variables": vars, "lists": lists, "scripts": scripts,
        });
        if is_stage { stage = obj } else { children.push(obj) }
    }
    for m in p["monitors"].as_array().into_iter().flatten() {
        let (cmd, key) = match m["opcode"].as_str() { Some("data_variable") => ("getVar:", "VARIABLE"), Some("data_listcontents") => ("contentsOfList:", "LIST"), _ => continue };
        let mode = match m["mode"].as_str() { Some("large") => 2, Some("slider") => 3, _ => 1 };
        children.push(json!({"cmd": cmd, "target": m["spriteName"].as_str().unwrap_or("Stage"), "param": m["params"][key], "x": m["x"], "y": m["y"],
            "width": m["width"], "height": m["height"], "mode": mode, "sliderMin": m["sliderMin"], "sliderMax": m["sliderMax"], "visible": m["visible"]}));
    }
    stage["children"] = json!(children);
    stage
}

#[cfg(test)]
mod tests {
    use super::*;
    fn project(blocks: J) -> J {
        json!({"targets": [{"isStage": true, "name": "Stage", "blocks": blocks,
            "costumes": [], "sounds": [], "variables": {}, "lists": {}}], "monitors": []})
    }
    fn block(opcode: &str, next: J, inputs: J) -> J {
        json!({"opcode": opcode, "next": next, "parent": null, "inputs": inputs,
               "fields": {}, "shadow": false, "topLevel": false})
    }
    #[test]
    fn cyclic_block_reference_terminates() {
        // "a" is a control_if whose condition is itself.
        let mut blocks = Map::new();
        blocks.insert("hat".into(), json!({"opcode": "event_whenflagclicked", "next": "a",
            "inputs": {}, "fields": {}, "shadow": false, "topLevel": true}));
        blocks.insert("a".into(), block("control_if", J::Null, json!({"CONDITION": [2, "a"]})));
        let out = convert(&project(J::Object(blocks)));
        assert!(out.to_string().contains("doIf"));
    }
    #[test]
    fn shared_block_reference_does_not_expand_exponentially() {
        // Each operator_add references the next block from both inputs: without
        // a visited set this is 2^30 nodes from 31 blocks.
        let mut blocks = Map::new();
        blocks.insert("hat".into(), json!({"opcode": "event_whenflagclicked", "next": "s",
            "inputs": {}, "fields": {}, "shadow": false, "topLevel": true}));
        blocks.insert("s".into(), json!({"opcode": "data_setvariableto", "next": null,
            "inputs": {"VALUE": [3, "b0"]}, "fields": {"VARIABLE": ["x", null]},
            "shadow": false, "topLevel": false}));
        for i in 0..30 {
            let next = format!("b{}", i + 1);
            blocks.insert(format!("b{i}"), block("operator_add", J::Null,
                json!({"NUM1": [3, next], "NUM2": [3, next]})));
        }
        blocks.insert("b30".into(), block("operator_add", J::Null,
            json!({"NUM1": [1, [4, "1"]], "NUM2": [1, [4, "2"]]})));
        let out = convert(&project(J::Object(blocks)));
        assert!(out.to_string().len() < 10_000);
    }
    #[test]
    fn one_element_primitive_does_not_panic() {
        assert_eq!(primitive(&[json!(12)]), json!(["readVariable", J::Null]));
        assert_eq!(primitive(&[json!(13)]), json!(["contentsOfList:", J::Null]));
    }
}
