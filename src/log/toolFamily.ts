// Tool name colour by family; anything else stays muted.
export const TOOL_FAMILY: Record<string, string> = {
  Read: "file",
  Edit: "edit", Write: "edit", MultiEdit: "edit", NotebookEdit: "edit",
  Bash: "shell", BashOutput: "shell", KillShell: "shell", Monitor: "shell",
  Grep: "search", Glob: "search", WebSearch: "search", WebFetch: "search", ToolSearch: "search",
  Agent: "agent", Task: "agent", SendMessage: "agent", Skill: "agent", TaskCreate: "agent", TaskUpdate: "agent",
};

// The Assistant's tools by their own names, without the prefix Claude Code gives a tool server's tools.
export const toolName = (name: string) => name.replace(/^mcp__harness__/, "");

// A step box's letter: the tool's initial, and E for every kind of edit.
export const toolMark = (name: string) => (TOOL_FAMILY[name] === "edit" ? "E" : toolName(name)[0]);
