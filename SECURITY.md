# Security Policy

## Supported Versions

UICraft is currently in pre-1.0 active development (`0.1.x`). Security fixes are applied to the latest `main` branch.

| Version | Supported |
| :--- | :---: |
| `main` / `0.1.x` | Yes |

## Security Scope

In addition to traditional memory safety, rendering/GPU shader safety, file-system path handling (`FileStorage`, `uicraft-cli`), and dependency supply-chain issues, UICraft explicitly treats **AI Agent Guardrail bypasses** in `uicraft-agent` as security-relevant:

- Exposure of `AgentMark::Secret` values in `snapshot`, `observe`, `query`, `act`, MCP, or CLI outputs.
- Execution of actions against `AgentMark::OffLimits` nodes or their descendants.
- Bypassing `AgentMark::Confirm` human-confirmation requirements.

## Reporting a Vulnerability

**Please do not report security vulnerabilities through public GitHub issues.**

Instead, please report them privately via **GitHub Private Vulnerability Reporting** (Security tab → *Report a vulnerability*) or contact the repository maintainer directly with:

1. A clear description of the vulnerability and affected crate(s).
2. Minimal reproduction steps or a failing test case.
3. Potential impact and any suggested remediation.

We aim to acknowledge reports within **72 hours** and coordinate a fix before public disclosure.
