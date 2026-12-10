import "@/styles/index.css";

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "@/app/App";

// The webview's own menu (Back, Refresh, Print) has no place in a desktop app. Text fields keep
// theirs for cut, copy and paste.
if (!import.meta.env.DEV)
  window.addEventListener("contextmenu", (event) => {
    const editable =
      event.target instanceof HTMLElement &&
      (event.target.isContentEditable || event.target.matches("input, textarea"));
    if (!editable) event.preventDefault();
  });

createRoot(document.getElementById("root") as HTMLElement).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
