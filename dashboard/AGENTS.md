<!-- intent-skills:start -->

## Skill Loading

Before a substantial change, run `just dashboard-intent list` from the repository root and `just dashboard-intent load <package>#<skill>` for the most specific matching skill.

<!-- intent-skills:end -->

# Dashboard guidance

Production TanStack Start dashboard for a private household iPad: glanceable information, home controls and focused feature views.

- Read [release issue #69](https://github.com/patrickhaahr/openhome/issues/69), its UI clarification and the feature sub-issue for scope and acceptance criteria.
- Rules, data, integrations and credentials stay in the Axum API.
- Use shadcn/ui components (`just dashboard-add <component>`) and Tailwind utilities on the theme tokens: app-wide tokens in `src/styles.css`, an area's own in `src/<area>.theme.css` prefixed with the area, each registered in `cn` (`src/lib/utils.ts`). Use `@utility` in `src/<area>.utilities.css` only for what utilities cannot express. Hook tests and scripts on `data-slot`, roles and visible text, not classes.
- Design for iPad touch in landscape and portrait, accessible contrast, reduced motion and older-device performance. For a Safari- or device-specific issue, use [ipad-control](.agents/skills/ipad-control/SKILL.md) on the attached iPad.
- Public code, fixtures and screenshots use anonymous synthetic data.
- Prove a styling change keeps the look with `just dashboard-parity [id-substring ...]`; any non-zero pixel count in `.parity/latest/summary.json` is a real rendering change.
