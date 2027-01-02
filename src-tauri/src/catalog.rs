//! A task-scoped service catalog. Discovery never grants execution.
use serde_json::{json, Value};
pub struct Tool {
    pub name: &'static str,
    pub description: &'static str,
    pub fields: &'static [&'static str],
    pub scope: &'static str,
}
const TOOLS: [Tool; 6] = [
    Tool {
        name: "read",
        description: "Read UTF-8 project file, relative path",
        fields: &["path"],
        scope: "inspect",
    },
    Tool {
        name: "search",
        description: "Search project text for a literal string",
        fields: &["query"],
        scope: "inspect",
    },
    Tool {
        name: "edit",
        description: "Replace a unique exact substring after reading the file",
        fields: &["path", "find", "replacement"],
        scope: "change",
    },
    Tool {
        name: "write",
        description: "Create file or replace entire file after read",
        fields: &["path", "content"],
        scope: "change",
    },
    Tool {
        name:"patch",
        description:"Replace multiple unique nonoverlapping substrings in a previously read file. Use the original text for each match.",
        fields:&["path","hunks"],
        scope:"change",
    },
    Tool {
        name: "run",
        description: "Run approved argv. When remote_tools enabled, use remote-mcp or live-browser with a public HTTPS URL instead of a file. MCP stdio: mcp server.cjs list OR mcp server.cjs call NAME JSON_OBJECT. Chromium: browser or playwright followed by index.html JSON_ARRAY_OF_STEPS. Each step is [click|wait, CSS] or [fill|expect, CSS, text]. Computer use inside Chromium: [point,x,y] on 1280x720, [type,text], [scroll,pixels], [press,Tab|Enter|Space|Escape|ArrowDown|ArrowUp|Backspace]. For a fresh offline Linux desktop use computer JSON_STEPS with the same point/type/press/scroll actions at 960x600. Notes starts focused, with a calculator and clock beside it. The result includes note text and focused window. Encode every argument as a string.",
        fields: &["args"],
        scope: "sandbox",
    },
];
pub fn available(plan: bool, commands: bool) -> impl Iterator<Item = &'static Tool> {
    TOOLS.iter().filter(move |t| match t.scope {
        "inspect" => true,
        "change" => !plan,
        "sandbox" => !plan && commands,
        _ => false,
    })
}
pub fn schemas(anthropic: bool, plan: bool, commands: bool) -> Vec<Value> {
    available(plan,commands).map(|t|{
 let mut properties=json!({});
 for f in t.fields{properties[f]=if *f=="hunks"{json!({"type":"array","items":{"type":"object","properties":{"find":{"type":"string"},"replacement":{"type":"string"}},"required":["find","replacement"],"additionalProperties":false}})}else if *f=="args"{json!({"type":"array","items":{"type":"string"}})}else{json!({"type":"string"})};}
 let schema=json!({"type":"object","properties":properties,"required":t.fields,"additionalProperties":false});
 if anthropic{json!({"name":t.name,"description":t.description,"input_schema":schema})}
 else{json!({"type":"function","name":t.name,"description":t.description,"parameters":schema,"strict":true})}
 }).collect()
}
#[cfg(test)]
mod tests {
    #[test]
    fn profiles() {
        assert_eq!(super::schemas(false, true, true).len(), 2);
        assert_eq!(super::schemas(true, false, false).len(), 5);
        assert_eq!(super::schemas(false, false, true)[5]["name"], "run");
    }
}
