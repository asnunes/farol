import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { ReviewQueries } from "./ReviewQueries";
import App from "./App";
import "./styles.css";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <ReviewQueries><App /></ReviewQueries>
  </StrictMode>,
);
