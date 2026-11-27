import React from "react";
import ReactDOM from "react-dom/client";
import { Toaster } from "sonner";
import App from "./App";
import "./styles.css";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
    <Toaster
      theme="dark"
      position="bottom-right"
      toastOptions={{
        style: {
          background: "#11161f",
          border: "1px solid #1e2937",
          color: "#e7ecf3",
          borderRadius: "14px",
        },
      }}
    />
  </React.StrictMode>,
);
