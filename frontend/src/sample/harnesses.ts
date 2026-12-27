/** How the programs of the sample are set. The list is the real one, as the backend gives it. */
import type { Harness, Preset, Provider } from '../data/harnesses'

export const HARNESSES = {
 "endpoints": [{"id": "my-box", "name": "My box", "format": "chat", "url": "http://localhost:8080/v1", "hasKey": false, "models": [{"id": "coder", "name": "Coder", "context": 128000, "output": 0}, {"id": "coder-small", "name": "Coder small", "context": 32000, "output": 0}]}, {"id": "cloud", "name": "Cloud", "format": "responses", "url": "https://api.example.com/v1", "hasKey": true, "models": [{"id": "large", "name": "Large", "context": 1000000, "output": 0}, {"id": "quick", "name": "Quick", "context": 200000, "output": 0}, {"id": "medium", "name": "Medium", "context": 200000, "output": 0}, {"id": "small", "name": "Small", "context": 200000, "output": 0}, {"id": "reasoner", "name": "Reasoner", "context": 200000, "output": 0}, {"id": "vision", "name": "Vision", "context": 200000, "output": 0}, {"id": "draft", "name": "Draft", "context": 200000, "output": 0}, {"id": "long", "name": "Long", "context": 200000, "output": 0}]}],
 "harnesses": [
{
 "docs": "https://github.com/zRuvix/Harnex#harnex-agent",
 "given": false,
 "id": "hx",
 "install": "",
 "key": null,
 "knobs": [
  {
   "id": "helperModel",
   "name": "Model for its helpers",
   "about": "A quick one saves time and money. Without one they use the same.",
   "kind": {
    "as": "model"
   }
  },
  {
   "id": "fallback",
   "name": "Model when the first fails",
   "about": "It goes on with this one when the other cannot be reached.",
   "kind": {
    "as": "model"
   }
  },
  {
   "id": "unchecked",
   "name": "Never look over its work again",
   "about": "It otherwise runs a check when it changed code and tried nothing.",
   "kind": {
    "as": "switch"
   }
  },
  {
   "id": "projectMcp",
   "name": "Tools a project brings along",
   "about": "The servers in its .mcp.json. You are asked about each.",
   "kind": {
    "as": "switch"
   }
  }
 ],
 "program": "/usr/local/bin/harnex",
 "seen": {
  "version": "",
  "state": "ready",
  "at": 0,
  "options": [
   {
    "id": "model",
    "name": "Model",
    "kind": "model",
    "value": "my-box/coder",
    "choices": [
     {
      "value": "my-box/coder",
      "name": "Coder",
      "about": "My box"
     },
     {
      "value": "my-box/coder-small",
      "name": "Coder small",
      "about": "My box"
     },
     {
      "value": "cloud/large",
      "name": "Large",
      "about": "Cloud"
     },
     {
      "value": "cloud/quick",
      "name": "Quick",
      "about": "Cloud"
     },
      {"value": "cloud/medium", "name": "Medium", "about": "Cloud"},
      {"value": "cloud/small", "name": "Small", "about": "Cloud"},
      {"value": "cloud/reasoner", "name": "Reasoner", "about": "Cloud"},
      {"value": "cloud/vision", "name": "Vision", "about": "Cloud"},
      {"value": "cloud/draft", "name": "Draft", "about": "Cloud"},
      {"value": "cloud/long", "name": "Long", "about": "Cloud"}
    ]
   },
   {
    "id": "effort",
    "name": "Effort",
    "kind": "effort",
    "value": "usual",
    "choices": [
     {
      "value": "usual",
      "name": "Usual"
     },
     {
      "value": "low",
      "name": "Low"
     },
     {
      "value": "medium",
      "name": "Medium"
     },
     {
      "value": "high",
      "name": "High"
     },
     {
      "value": "xhigh",
      "name": "Very high"
     },
     {
      "value": "max",
      "name": "Most"
     }
    ]
   }
  ]
 },
 "setup": {
  "program": "",
  "args": "",
  "env": [],
  "knobs": {},
  "options": {},
  "helpers": true,
  "shared": true
 },
 "shares": true,
 "signIn": "",
 "takes": [
  "google",
  "chat",
  "anthropic",
  "responses"
 ]
},
  {
   "docs": "https://code.claude.com/docs",
   "given": false,
   "id": "claude",
   "install": "npm install -g @anthropic-ai/claude-code",
   "key": "ANTHROPIC_API_KEY",
   "knobs": [
    {
     "about": "Leave it empty to let it choose.",
     "id": "helperModel",
     "kind": {
      "as": "text"
     },
     "name": "Model for its helpers"
    },
    {
     "about": "In tokens.",
     "id": "output",
     "kind": {
      "as": "text"
     },
     "name": "Longest answer"
    },
    {
     "about": "No statistics and no reports of errors.",
     "id": "quietNet",
     "kind": {
      "as": "switch"
     },
     "name": "Only the connections it needs"
    }
   ],
   "program": "/usr/local/bin/claude",
   "seen": {
    "version": "",
    "state": "ready",
    "options": [
     {
      "id": "model",
      "name": "Model",
      "kind": "model",
      "value": "usual",
      "choices": [
       {
        "value": "usual",
        "name": "Usual model",
        "about": "What the program picks itself"
       },
       {
        "value": "large",
        "name": "Largest model",
        "about": "For hard problems, and slower"
       },
       {
        "value": "fast",
        "name": "Fastest model",
        "about": "For small things"
       }
      ]
     },
     {
      "id": "effort",
      "name": "Effort",
      "kind": "effort",
      "value": "default",
      "choices": [
       {
        "value": "default",
        "name": "Usual effort"
       },
       {
        "value": "low",
        "name": "Low"
       },
       {
        "value": "medium",
        "name": "Medium"
       },
       {
        "value": "high",
        "name": "High"
       }
      ]
     },
     {
      "id": "thinking",
      "name": "Shows its thinking",
      "kind": "other",
      "value": "on",
      "choices": [
       {
        "value": "on",
        "name": "On"
       },
       {
        "value": "off",
        "name": "Off"
       }
      ]
     }
    ],
    "at": 0
   },
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": true,
   "signIn": "claude auth login",
   "takes": [
    "anthropic"
   ]
  },
  {
   "docs": "https://developers.openai.com/codex",
   "given": false,
   "id": "codex",
   "install": "npm install -g @openai/codex",
   "key": "OPENAI_API_KEY",
   "knobs": [
    {
     "about": "Inside its own sandbox.",
     "id": "net",
     "kind": {
      "as": "switch"
     },
     "name": "Commands may use the network"
    },
    {
     "about": "Where it looks things up.",
     "id": "search",
     "kind": {
      "as": "pick",
      "of": [
       [
        "cached",
        "What is stored"
       ],
       [
        "live",
        "Live"
       ],
       [
        "disabled",
        "Not at all"
       ]
      ]
     },
     "name": "Searching the web"
    },
    {
     "about": "",
     "id": "summary",
     "kind": {
      "as": "pick",
      "of": [
       [
        "auto",
        "As it likes"
       ],
       [
        "concise",
        "Short"
       ],
       [
        "detailed",
        "In detail"
       ],
       [
        "none",
        "Nothing"
       ]
      ]
     },
     "name": "What it tells of its thinking"
    }
   ],
   "program": "/usr/local/bin/codex",
   "seen": {
    "version": "",
    "state": "ready",
    "options": [
     {
      "id": "model",
      "name": "Model",
      "kind": "model",
      "value": "usual",
      "choices": [
       {
        "value": "usual",
        "name": "Usual model",
        "about": "What the program picks itself"
       },
       {
        "value": "large",
        "name": "Largest model",
        "about": "For hard problems, and slower"
       },
       {
        "value": "fast",
        "name": "Fastest model",
        "about": "For small things"
       }
      ]
     },
     {
      "id": "effort",
      "name": "Effort",
      "kind": "effort",
      "value": "default",
      "choices": [
       {
        "value": "default",
        "name": "Usual effort"
       },
       {
        "value": "low",
        "name": "Low"
       },
       {
        "value": "medium",
        "name": "Medium"
       },
       {
        "value": "high",
        "name": "High"
       }
      ]
     }
    ],
    "at": 0
   },
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": true,
   "signIn": "codex login",
   "takes": [
    "responses"
   ]
  },
  {
   "docs": "https://antigravity.google/docs/cli/reference/",
   "given": false,
   "id": "antigravity",
   "install": "curl -fsSL https://antigravity.google/cli/install.sh | bash",
   "key": "GEMINI_API_KEY",
   "knobs": [
    {
     "about": "They then cannot reach what is outside of the project.",
     "id": "sandbox",
     "kind": {
      "as": "switch"
     },
     "name": "Commands in a sandbox"
    },
    {
     "about": "A name from `agy agents`. Leave it empty for its usual one.",
     "id": "agent",
     "kind": {
      "as": "text"
     },
     "name": "Which of its agents"
    },
    {
     "about": "It then sends nothing about how it is used.",
     "id": "quiet",
     "kind": {
      "as": "switch"
     },
     "name": "No statistics"
    }
   ],
   "program": "/usr/local/bin/agy",
   "seen": {
    "version": "",
    "state": "ready",
    "options": [
     {
      "id": "model",
      "name": "Model",
      "kind": "model",
      "value": "usual",
      "choices": [
       {
        "value": "usual",
        "name": "Usual model",
        "about": "What the program picks itself"
       },
       {
        "value": "large",
        "name": "Largest model",
        "about": "For hard problems, and slower"
       },
       {
        "value": "fast",
        "name": "Fastest model",
        "about": "For small things"
       }
      ]
     },
     {
      "id": "effort",
      "name": "Effort",
      "kind": "effort",
      "value": "default",
      "choices": [
       {
        "value": "default",
        "name": "Usual effort"
       },
       {
        "value": "low",
        "name": "Low"
       },
       {
        "value": "medium",
        "name": "Medium"
       },
       {
        "value": "high",
        "name": "High"
       }
      ]
     }
    ],
    "at": 0
   },
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": false,
   "signIn": "agy login",
   "takes": []
  },
  {
   "docs": "https://docs.x.ai/build/overview",
   "given": false,
   "id": "grok",
   "install": "curl -fsSL https://x.ai/cli/unified/install.sh | bash",
   "key": "XAI_API_KEY",
   "knobs": [
    {
     "about": "Its own way to read pages. The browser in Harnex works without it.",
     "id": "fetch",
     "kind": {
      "as": "pick",
      "of": [
       [
        "1",
        "On"
       ],
       [
        "0",
        "Off"
       ]
      ]
     },
     "name": "Reading pages"
    },
    {
     "about": "What it remembers from one conversation to the next.",
     "id": "memory",
     "kind": {
      "as": "pick",
      "of": [
       [
        "1",
        "On"
       ],
       [
        "0",
        "Off"
       ]
      ]
     },
     "name": "Its own memory"
    },
    {
     "about": "",
     "id": "updates",
     "kind": {
      "as": "switch"
     },
     "name": "Never update by itself"
    }
   ],
   "program": "/usr/local/bin/grok",
   "seen": {
    "version": "",
    "state": "signIn",
    "options": [
     {
      "id": "model",
      "name": "Model",
      "kind": "model",
      "value": "usual",
      "choices": [
       {
        "value": "usual",
        "name": "Usual model",
        "about": "What the program picks itself"
       },
       {
        "value": "large",
        "name": "Largest model",
        "about": "For hard problems, and slower"
       },
       {
        "value": "fast",
        "name": "Fastest model",
        "about": "For small things"
       }
      ]
     },
     {
      "id": "effort",
      "name": "Effort",
      "kind": "effort",
      "value": "default",
      "choices": [
       {
        "value": "default",
        "name": "Usual effort"
       },
       {
        "value": "low",
        "name": "Low"
       },
       {
        "value": "medium",
        "name": "Medium"
       },
       {
        "value": "high",
        "name": "High"
       }
      ]
     }
    ],
    "at": 0
   },
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": true,
   "signIn": "grok login",
   "takes": [
    "chat",
    "responses"
   ]
  },
  {
   "docs": "https://cursor.com/cli",
   "given": false,
   "id": "cursor",
   "install": "curl https://cursor.com/install -fsS | bash",
   "key": "CURSOR_API_KEY",
   "knobs": [],
   "program": "/usr/local/bin/cursor-agent",
   "seen": {
    "version": "",
    "state": "ready",
    "options": [
     {
      "id": "model",
      "name": "Model",
      "kind": "model",
      "value": "usual",
      "choices": [
       {
        "value": "usual",
        "name": "Usual model",
        "about": "What the program picks itself"
       },
       {
        "value": "large",
        "name": "Largest model",
        "about": "For hard problems, and slower"
       },
       {
        "value": "fast",
        "name": "Fastest model",
        "about": "For small things"
       }
      ]
     }
    ],
    "at": 0
   },
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": false,
   "signIn": "cursor-agent login",
   "takes": []
  },
  {
   "docs": "https://opencode.ai/docs",
   "given": false,
   "id": "opencode",
   "install": "npm install -g opencode-ai",
   "key": null,
   "knobs": [
    {
     "about": "For titles and the like, as provider/model.",
     "id": "small",
     "kind": {
      "as": "text"
     },
     "name": "Model for small things"
    },
    {
     "about": "",
     "id": "lsp",
     "kind": {
      "as": "pick",
      "of": [
       [
        "false",
        "On"
       ],
       [
        "true",
        "Off"
       ]
      ]
     },
     "name": "Language servers"
    },
    {
     "about": "",
     "id": "pure",
     "kind": {
      "as": "switch"
     },
     "name": "Without plugins"
    }
   ],
   "program": "/usr/local/bin/opencode",
   "seen": {
    "version": "",
    "state": "ready",
    "options": [
     {
      "id": "model",
      "name": "Model",
      "kind": "model",
      "value": "usual",
      "choices": [
       {
        "value": "usual",
        "name": "Usual model",
        "about": "What the program picks itself"
       },
       {
        "value": "large",
        "name": "Largest model",
        "about": "For hard problems, and slower"
       },
       {
        "value": "fast",
        "name": "Fastest model",
        "about": "For small things"
       }
      ]
     }
    ],
    "at": 0
   },
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": true,
   "signIn": "opencode auth login",
   "takes": [
    "chat",
    "anthropic"
   ]
  },
  {
   "docs": "https://pi.dev",
   "given": true,
   "id": "pi",
   "install": "npm install -g @earendil-works/pi-coding-agent",
   "key": null,
   "knobs": [
    {
     "about": "Names with commas between them. Leave it empty for its usual ones.",
     "id": "tools",
     "kind": {
      "as": "text"
     },
     "name": "Tools it has"
    },
    {
     "about": "",
     "id": "noSkills",
     "kind": {
      "as": "switch"
     },
     "name": "Without skills"
    },
    {
     "about": "It then does not read what the project says about itself.",
     "id": "noContext",
     "kind": {
      "as": "switch"
     },
     "name": "Without AGENTS.md"
    },
    {
     "about": "It then does not look for new models or versions.",
     "id": "offline",
     "kind": {
      "as": "switch"
     },
     "name": "Starts without the network"
    }
   ],
   "program": "/usr/local/bin/pi",
   "seen": {
    "version": "",
    "state": "ready",
    "options": [
     {
      "id": "model",
      "name": "Model",
      "kind": "model",
      "value": "usual",
      "choices": [
       {
        "value": "usual",
        "name": "Usual model",
        "about": "What the program picks itself"
       },
       {
        "value": "large",
        "name": "Largest model",
        "about": "For hard problems, and slower"
       },
       {
        "value": "fast",
        "name": "Fastest model",
        "about": "For small things"
       }
      ]
     },
     {
      "id": "effort",
      "name": "Effort",
      "kind": "effort",
      "value": "default",
      "choices": [
       {
        "value": "default",
        "name": "Usual effort"
       },
       {
        "value": "low",
        "name": "Low"
       },
       {
        "value": "medium",
        "name": "Medium"
       },
       {
        "value": "high",
        "name": "High"
       }
      ]
     }
    ],
    "at": 0
   },
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": true,
   "signIn": "pi",
   "takes": [
    "chat",
    "anthropic",
    "responses",
    "google"
   ]
  },
  {
   "docs": "https://commandcode.ai/docs",
   "given": false,
   "id": "command",
   "install": "npm install -g command-code",
   "key": "COMMAND_CODE_API_KEY",
   "knobs": [
    {
     "about": "Nothing goes to Command Code itself. Add a provider with /connect in it first.",
     "id": "local",
     "kind": {
      "as": "switch"
     },
     "name": "Only your own providers"
    },
    {
     "about": "",
     "id": "updates",
     "kind": {
      "as": "switch"
     },
     "name": "Never update by itself"
    }
   ],
   "program": null,
   "seen": null,
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": false,
   "signIn": "command-code login",
   "takes": []
  },
  {
   "docs": "https://geminicli.com/docs",
   "given": false,
   "id": "gemini",
   "install": "npm install -g @google/gemini-cli",
   "key": "GEMINI_API_KEY",
   "knobs": [
    {
     "about": "Needs Docker or Podman, or a Mac.",
     "id": "sandbox",
     "kind": {
      "as": "switch"
     },
     "name": "Commands run in a sandbox"
    },
    {
     "about": "Names with commas between them, or none.",
     "id": "extensions",
     "kind": {
      "as": "text"
     },
     "name": "Extensions it has"
    }
   ],
   "program": "/usr/local/bin/gemini",
   "seen": {
    "version": "",
    "state": "ready",
    "options": [
     {
      "id": "model",
      "name": "Model",
      "kind": "model",
      "value": "usual",
      "choices": [
       {
        "value": "usual",
        "name": "Usual model",
        "about": "What the program picks itself"
       },
       {
        "value": "large",
        "name": "Largest model",
        "about": "For hard problems, and slower"
       },
       {
        "value": "fast",
        "name": "Fastest model",
        "about": "For small things"
       }
      ]
     }
    ],
    "at": 0
   },
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": false,
   "signIn": "gemini",
   "takes": [
    "google"
   ]
  },
  {
   "docs": "https://docs.github.com/copilot/how-tos/copilot-cli",
   "given": false,
   "id": "copilot",
   "install": "npm install -g @github/copilot",
   "key": "GITHUB_TOKEN",
   "knobs": [
    {
     "about": "",
     "id": "noMcps",
     "kind": {
      "as": "switch"
     },
     "name": "Without its own GitHub tools"
    },
    {
     "about": "",
     "id": "noRules",
     "kind": {
      "as": "switch"
     },
     "name": "Without the project's instructions"
    }
   ],
   "program": null,
   "seen": null,
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": true,
   "signIn": "copilot login",
   "takes": [
    "chat",
    "anthropic",
    "responses"
   ]
  },
  {
   "docs": "https://qwenlm.github.io/qwen-code-docs",
   "given": false,
   "id": "qwen",
   "install": "npm install -g @qwen-code/qwen-code",
   "key": "OPENAI_API_KEY",
   "knobs": [
    {
     "about": "1 means that helpers have none of their own.",
     "id": "depth",
     "kind": {
      "as": "text"
     },
     "name": "How deep helpers may go"
    },
    {
     "about": "Up to three, with commas between them.",
     "id": "fallback",
     "kind": {
      "as": "text"
     },
     "name": "Model when the first is busy"
    }
   ],
   "program": null,
   "seen": null,
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": true,
   "signIn": "qwen",
   "takes": [
    "chat",
    "anthropic",
    "google"
   ]
  },
  {
   "docs": "https://kilo.ai/docs",
   "given": false,
   "id": "kilo",
   "install": "npm install -g @kilocode/cli",
   "key": null,
   "knobs": [
    {
     "about": "For titles and the like, as provider/model.",
     "id": "small",
     "kind": {
      "as": "text"
     },
     "name": "Model for small things"
    },
    {
     "about": "",
     "id": "pure",
     "kind": {
      "as": "switch"
     },
     "name": "Without plugins"
    }
   ],
   "program": null,
   "seen": null,
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": true,
   "signIn": "kilo auth login",
   "takes": [
    "chat",
    "anthropic"
   ]
  },
  {
   "docs": "https://docs.factory.com",
   "given": false,
   "id": "droid",
   "install": "npm install -g droid",
   "key": "FACTORY_API_KEY",
   "knobs": [
    {
     "about": "",
     "id": "quiet",
     "kind": {
      "as": "switch"
     },
     "name": "No statistics"
    },
    {
     "about": "They are not copied to Factory.",
     "id": "local",
     "kind": {
      "as": "switch"
     },
     "name": "Conversations stay here"
    }
   ],
   "program": null,
   "seen": null,
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": false,
   "signIn": "droid",
   "takes": []
  },
  {
   "docs": "https://docs.cline.bot",
   "given": false,
   "id": "cline",
   "install": "npm install -g cline",
   "key": null,
   "knobs": [],
   "program": null,
   "seen": null,
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": false,
   "signIn": "cline auth",
   "takes": []
  },
  {
   "docs": "https://docs.augmentcode.com/cli",
   "given": false,
   "id": "auggie",
   "install": "npm install -g @augmentcode/auggie",
   "key": null,
   "knobs": [
    {
     "about": "Names with commas between them. Leave it empty for its usual ones.",
     "id": "tools",
     "kind": {
      "as": "text"
     },
     "name": "Tools it has"
    }
   ],
   "program": null,
   "seen": null,
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": false,
   "signIn": "auggie auth login",
   "takes": []
  },
  {
   "docs": "https://docs.qoder.com/cli",
   "given": false,
   "id": "qoder",
   "install": "npm install -g @qoder-ai/qodercli",
   "key": null,
   "knobs": [
    {
     "about": "In tokens.",
     "id": "output",
     "kind": {
      "as": "text"
     },
     "name": "Longest answer"
    }
   ],
   "program": null,
   "seen": null,
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": false,
   "signIn": "qodercli login",
   "takes": []
  },
  {
   "docs": "https://docs.mistral.ai/mistral-vibe",
   "given": false,
   "id": "vibe",
   "install": "uv tool install mistral-vibe",
   "key": "MISTRAL_API_KEY",
   "knobs": [],
   "program": null,
   "seen": null,
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": false,
   "signIn": "vibe-acp --setup",
   "takes": []
  },
  {
   "docs": "https://block.github.io/goose",
   "given": false,
   "id": "goose",
   "install": "See block.github.io/goose",
   "key": null,
   "knobs": [],
   "program": null,
   "seen": null,
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": false,
   "signIn": "goose configure",
   "takes": []
  },
  {
   "docs": "https://www.kimi.com/code/docs/en",
   "given": false,
   "id": "kimi",
   "install": "npm install -g @moonshot-ai/kimi-code",
   "key": null,
   "knobs": [],
   "program": null,
   "seen": null,
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": false,
   "signIn": "kimi",
   "takes": []
  },
  {
   "docs": "https://kiro.dev/docs/cli",
   "given": false,
   "id": "kiro",
   "install": "curl -fsSL https://cli.kiro.dev/install | bash",
   "key": null,
   "knobs": [],
   "program": null,
   "seen": null,
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": false,
   "signIn": "kiro-cli login",
   "takes": []
  },
  {
   "docs": "https://junie.jetbrains.com/docs",
   "given": false,
   "id": "junie",
   "install": "curl -fsSL https://junie.jetbrains.com/install.sh | bash",
   "key": null,
   "knobs": [],
   "program": null,
   "seen": null,
   "setup": {
    "program": "",
    "args": "",
    "env": [],
    "knobs": {},
    "options": {},
    "helpers": true,
    "shared": true
   },
   "shares": false,
   "signIn": "junie",
   "takes": []
  }
 ],
 "presets": [
  {
   "doors": [
    [
     "anthropic",
     "https://openrouter.ai/api"
    ],
    [
     "chat",
     "https://openrouter.ai/api/v1"
    ],
    [
     "responses",
     "https://openrouter.ai/api/v1"
    ]
   ],
   "example": "maker/model",
   "id": "openrouter",
   "keys": "https://openrouter.ai/keys",
   "name": "OpenRouter"
  },
  {
   "doors": [
    [
     "anthropic",
     "https://api.anthropic.com"
    ]
   ],
   "example": "Leave it empty for its usual one",
   "id": "anthropic",
   "keys": "https://platform.claude.com/settings/keys",
   "name": "Anthropic"
  },
  {
   "doors": [
    [
     "responses",
     "https://api.openai.com/v1"
    ],
    [
     "chat",
     "https://api.openai.com/v1"
    ]
   ],
   "example": "The model's name",
   "id": "openai",
   "keys": "https://platform.openai.com/api-keys",
   "name": "OpenAI"
  },
  {
   "doors": [
    [
     "google",
     "https://generativelanguage.googleapis.com"
    ],
    [
     "chat",
     "https://generativelanguage.googleapis.com/v1beta/openai"
    ]
   ],
   "example": "The model's name",
   "id": "gemini",
   "keys": "https://aistudio.google.com/apikey",
   "name": "Google Gemini"
  },
  {
   "doors": [
    [
     "chat",
     "https://api.x.ai/v1"
    ],
    [
     "responses",
     "https://api.x.ai/v1"
    ]
   ],
   "example": "The model's name",
   "id": "xai",
   "keys": "https://console.x.ai",
   "name": "xAI"
  },
  {
   "doors": [
    [
     "chat",
     "http://localhost:11434/v1"
    ],
    [
     "anthropic",
     "http://localhost:11434"
    ],
    [
     "responses",
     "http://localhost:11434/v1"
    ]
   ],
   "example": "What `ollama list` shows",
   "id": "ollama",
   "keys": "",
   "name": "Ollama on this computer"
  }
 ],
 "provider": {
  "id": "openrouter",
  "name": "OpenRouter",
  "doors": [
   {
    "format": "anthropic",
    "url": "https://openrouter.ai/api"
   },
   {
    "format": "chat",
    "url": "https://openrouter.ai/api/v1"
   },
   {
    "format": "responses",
    "url": "https://openrouter.ai/api/v1"
   }
  ],
  "model": "maker/large-model",
  "hasKey": true
 },
 "mainApp": null,
 "atOnce": 0
} as unknown as { harnesses: Harness[]; presets: Preset[]; provider: Provider | null; mainApp: string | null; atOnce: number }
