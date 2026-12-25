# Build the wowcabulary design system in this repo

You work in the **pinkcards** repo. The UI is in `ui/` (React 18, TypeScript, Vite, plain CSS). The backend in `server/` is Rust; don't change it.

**Goal:** 41 design system components in `ui/src/ui/`, each with Storybook stories, behaviour tests and Playwright picture tests. After that, the existing screens use them, with every feature working as today.

Everything runs on this computer. **Don't use Chromatic or any other hosted visual testing service**, and don't add its packages.

## The files you work from

All in `docs/design-system/`:

| File | Use it for |
|---|---|
| `llms.txt` | The index of components |
| `specs/<Name>.md` | **The contract**: props, rules, combinations that are not allowed, keys, story names, picture tags, behaviour tests |
| `pictures/<Name>.png` | How it looks, light and dark |
| `reference/<Name>.html` | The drawn markup behind the picture. Take the look from it, not the structure: some parts are only drawn (a caret, a hover state) |
| `components.css` | The styles for that markup |
| `tokens.css`, `tokens.json` | The closed list of values |
| `starter/ui/` | Config, the picture test and a finished Button. Tested on a copy of this `ui` folder |
| `assets/` | Logo icon and the walrus, 13 poses, each with a `-dark` file |

Also read `README.md`, `CONTEXT.md` (use its words in the UI) and `docs/adr/`.

When two sources disagree: the spec wins over the reference, and the picture wins over your own taste. If a spec contradicts itself or cannot be built, stop and ask. Don't invent a third version.

## Rules

1. Components use only names from `tokens.css`. No raw colours, corners, text sizes or durations. `npm run check:tokens` must pass.
2. One folder per component: `Name.tsx`, `Name.module.css`, `Name.stories.tsx`. **Use CSS Modules.** Class names in `components.css` such as `.card`, `.row` and `.chip` clash with the current `style.css`, so never import `components.css`.
3. Refuse combinations from "Not allowed" in the TypeScript types where that is practical. Otherwise warn in development.
4. Use real elements: `button`, `a`, `input`, `label`. Use `margin-inline`, `padding-inline` and `text-align: start`, so right to left works.
5. Never read the clock, the network or `localStorage` inside a component. Pass values in. Make every timer length a prop with the default from the spec.
6. For Dialog, SidePanel and BottomSheet use the native `<dialog>` element. For Menu, Tooltip and Combobox use `@base-ui/react`. Only files in `ui/src/ui/` may import it. Ask before adding any other runtime dependency.
7. No product features that don't exist today. Components for screens that don't exist yet (review, plans, extension) live only in Storybook.
8. Never weaken a test to make it pass: don't skip it, don't raise the picture threshold, don't turn off an accessibility rule.

## Stories and tests

- Use the story names and the `Group/Name` title from the spec. Write stories as in `starter/ui/src/ui/Button/Button.stories.tsx` (`preview.meta`, `meta.story`).
- **Pictures:** put the tags from the spec on the story, for example `tags: ['vrt-light', 'vrt-dark']`. `tests/visual/stories.spec.ts` finds them; don't write a test file per component.
  - Show open menus, dialogs and tooltips through props (`open`), not through a play function.
  - Show hover, focus and pressed with `parameters.pseudo`.
  - Use fixed sample data from one shared file, `ui/src/ui/fixtures.ts`.
- **Behaviour:** one story with a `play` function for each row in "Behaviour tests", without `vrt-` tags. Find elements by role and name. `await` every `userEvent` and every `expect`. Import from `storybook/test`. For timers, set the prop to a short time and use `waitFor`.
- Rules marked `test` in a spec without a listed test also need one. Rules marked `axe` are covered by the accessibility addon, which is set to fail the test.
- Before you save a new picture, open it and compare it with `pictures/<Name>.png`. A first picture always passes, so this look is the only check that it is right.

## Step 0: make it safe

1. Run `git status`. There is uncommitted redesign work in `ui/`. It is mine: don't discard or rewrite it.
2. Create the branch `design-system`. Commit that work in `ui/` first, as it is, in its own commit. Commit `docs/design-system/` in a second one. Leave out `.DS_Store`, `ux-references/` and `wowcabulary-planning-prompt.md`.
3. Never push. Never commit `.env` or anything in `secrets/`.

## Step 1: tools

1. In `ui/`, update `vite` to `^8` and `@vitejs/plugin-react` to `^6`. Node must be 22.12 or newer; stop and tell me if it isn't. `npm run build` must pass before you go on.
2. Install as dev dependencies, on these major versions: `storybook@^11.1`, `@storybook/react-vite@^11.1`, `@storybook/addon-vitest@^11.1`, `@storybook/addon-a11y@^11.1`, `storybook-addon-pseudo-states@^11.1`, `vitest@^5`, `@vitest/browser-playwright@^5`, `playwright`, `@playwright/test`, `@types/node@^22`. Keep `playwright` and `@playwright/test` on the same version. Install as dependencies: `@fontsource-variable/inter`, `@fontsource/fredoka`. Don't run `storybook init`: it would write other config and example stories.
3. Copy `docs/design-system/starter/ui/` over `ui/`.
4. In `ui/tsconfig.json` set `"types": ["vite/client", "node"]` and `"include": ["src", ".storybook", "tests", "*.config.ts"]`.
5. Add these scripts to `ui/package.json`:

   ```json
   "storybook": "storybook dev -p 6006",
   "storybook:build": "storybook build",
   "test:stories": "vitest run --project storybook",
   "test:visual": "storybook build && playwright test",
   "test:visual:update": "storybook build && playwright test --update-snapshots",
   "check:tokens": "node src/styles/check-tokens.mjs src/ui"
   ```

6. In the root `package.json` add `storybook`, `test:stories`, `test:visual`, `test:visual:update` and `check:tokens`, each as `npm --prefix ui run <name>`. **`npm run storybook` from the repo root must open Storybook on http://localhost:6006.** Leave `dev` and `test` as they are.
7. Add `storybook-static/`, `playwright-report/` and `test-results/` to `.gitignore`. Commit `.storybook/storybook.lock` and `ui/tests/visual/__screenshots__/`.
8. Run `npx playwright install chromium` in `ui/`.

**Done when** `npm run build`, `test:stories` and `check:tokens` pass, and `test:visual` passes twice in a row after one `test:visual:update`. Then prove that the pictures catch mistakes: change `--color-danger` slightly, see `test:visual` fail, change it back.

**Stop here.** Tell me how to start Storybook and what you saw. Continue when I say so.

## Step 2: components, in this order

1. Icons (one `Icon` component, paths from the reference files), then the rest of Button: busy, done and icon. Then IconButton, Tag, StatusPill, Card, Logo, Walrus
2. Switch, FilterChip, SegmentedControl, TextField, Checkbox, RadioGroup
3. Toast, Banner, ProgressBar, JobRow, Skeleton, EmptyState
4. Sidebar, TopBar, SourceRow, CardRow, StatTile, PlayButton
5. ClozeSentence, AnswerField, AnswerDiff, RatingBar, AudioButton, WeekStrip
6. Menu, Tooltip, Dialog, SidePanel, BottomSheet, Combobox, SearchField
7. Notifications, TabBar, Breadcrumb, PlanCard, Nudge

Logo and Walrus have no spec file:
- **Logo:** `assets/icon-night.svg` with "wowcabulary" in `--text-brand`. Stories `Lockup` (`vrt-light`, `vrt-dark`) and `Icon` (`vrt-light`).
- **Walrus:** props `pose`, `size` (96) and `alt` (empty). It picks the `-dark` file by theme by itself. Story `AllPoses` (`vrt-light`, `vrt-dark`).

For each component: read the spec, look at the picture, build it, write the stories, run its behaviour tests (`npx vitest run --project storybook <Name>`), take its pictures, compare them, commit. One commit per component.

After each group run everything, and write me at most five lines: what is done, and anything that differs from the spec and why. Then go on to the next group.

## Step 3: use them in the app

The current code is the specification for behaviour. Keep every feature, disabled rule, reason text and `localStorage` key.

| Today | Becomes |
|---|---|
| `components/Switch.tsx` | Switch |
| `components/FilterPills.tsx` | FilterChip row. The active one is teal with a tick, not ink |
| `components/LangTabs.tsx` | SegmentedControl up to 4 languages, otherwise a FilterChip row |
| `components/JobPanel.tsx` | JobRow |
| `components/ResultBanner.tsx` | Toast for success and info. An error stays until it is closed |
| `components/Sidebar.tsx` | Sidebar, with only Cards and Settings. Service checks become its sources |
| `components/HeroActions.tsx` | Button, PlayButton styles for Sync, blockedReason for `status.*.reason` |
| `components/Icons.tsx` | Icon |
| `CardView.tsx`, `SettingsView.tsx` | Button, TextField, Checkbox, Combobox, Tag, StatusPill, Card |
| mascot SVGs in `assets/brand/` | Walrus: hello, thinking, cheering, asleep |

1. Load `tokens.css` and the two fonts in `main.tsx`, and remove the Google Fonts links from `index.html`. Keep the app on the light theme for now.
2. Replace one component at a time, one commit each. After each, delete the CSS in `style.css` and the names in `theme.css` that nothing uses any more.
3. Check the app with `npm run dev`. **Don't press Sync, Push, Export or Approve:** they use paid services or write to my Anki. For those states, use stories with sample data.

## Finish

- `npm run build`, `npm test`, `test:stories`, `test:visual` and `check:tokens` all pass.
- `README.md` has a short "Design system" part: the commands, how to approve a changed picture, and that pictures are per operating system.
- Report the real numbers of components, stories, behaviour tests and pictures, and every place where the result differs from a spec.
