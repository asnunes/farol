import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { ReviewQueries } from "./ReviewQueries";
import { ReviewDirectory } from "./review/ReviewDirectory";
import "./styles.css";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <ReviewQueries>
      <ReviewDirectory />
    </ReviewQueries>
  </StrictMode>,
);
