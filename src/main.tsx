import React from "react";
import ReactDOM from "react-dom/client";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import AgentInput from "./AgentInput";
import App from "./App";

const isAgentInput = isTauri() && getCurrentWindow().label === "agent-input";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {isAgentInput ? <AgentInput /> : <App />}
  </React.StrictMode>,
);
