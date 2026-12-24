// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import "./styles/tokens.css";
import "./styles/app.css";
import { Tooltip } from "@base-ui/react/tooltip";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./shell/App";

const root = document.getElementById("root");
if (root)
  createRoot(root).render(
    <StrictMode>
      <Tooltip.Provider delay={450}>
        <App />
      </Tooltip.Provider>
    </StrictMode>,
  );
