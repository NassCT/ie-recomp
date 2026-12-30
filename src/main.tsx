import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./i18n";
import "./styles/index.css";
import App from "./App";
import { bindTouchViewport } from "./lib/mobile";
import { blockBrowserChrome } from "./lib/browserChrome";

blockBrowserChrome();
bindTouchViewport();

createRoot(document.getElementById("root")!).render(<StrictMode><App /></StrictMode>);
