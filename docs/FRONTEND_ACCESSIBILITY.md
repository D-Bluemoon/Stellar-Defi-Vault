# Example frontend: accessibility

The goal is WCAG 2.2 level AA.

## Automated checks

`examples/frontend/e2e/tests/accessibility.spec.ts` runs axe-core with the
`wcag2a`, `wcag2aa`, `wcag21a`, `wcag21aa` and `wcag22aa` tags against the page
in each shipped language. The `Frontend E2E` workflow runs it.

Automated checks find only part of the problems, so do the manual pass below
before a release and after a change to the page.

## Manual keyboard pass

1. Reload the page and press Tab. Focus should start at the wallet button and
   move through every control in reading order.
2. Every focused control shows a visible outline.
3. Space or Enter activates the wallet button, the checkbox and the deposit
   button.
4. With the sponsor box ticked, the relayer URL field is reachable. With it
   unticked, the field is skipped.
5. There is no keyboard trap, including inside the wallet modal.

## Manual screen reader pass

Use NVDA with Firefox or VoiceOver with Safari.

1. The page language and heading are announced.
2. Each field is announced with its label ("Contract ID", "Amount").
3. Status messages ("Preparing deposit", errors, the transaction hash) are
   announced without moving focus. The status line is a `role="status"` region.
4. The disabled deposit button is announced as unavailable before connecting.
5. Repeat with `?lang=es` and check that the language is announced correctly.
