import "@fontsource-variable/inter";
import "@fontsource/fredoka/600.css";
import { createRoot } from "react-dom/client";
import App from "./App";
import "./styles/tokens.css";
import "./theme.css";
import "./style.css";

createRoot(document.getElementById("root")!).render(<App />);
