import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { localeReady } from "./i18n";
import "./styles/index.css";
import App from "./App";
import { blockBrowserChrome } from "./lib/browserChrome";

blockBrowserChrome();

void localeReady.then(() => {
  createRoot(document.getElementById("root")!).render(<StrictMode><App /></StrictMode>);
});
