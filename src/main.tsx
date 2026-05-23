import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles/globals.css";
import App from "./App";
import Overlay from "./pages/Overlay";

// Prosty hash-router: #/overlay → okno overlay, wszystko inne → Settings (App).
function pickRoot() {
  const hash = window.location.hash.replace(/^#\/?/, "");
  if (hash === "overlay") {
    document.body.classList.add("overlay-window");
    return <Overlay />;
  }
  return <App />;
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>{pickRoot()}</StrictMode>,
);
