import { expect, test } from "vitest"
import { fraction } from "@/lib/fraction"

test("fraction formats 0..1 shares as CSS percentages", () => {
  expect(fraction(0)).toBe("0%")
  expect(fraction(0.25)).toBe("25%")
  expect(fraction(0.8)).toBe("80%")
  expect(fraction(1)).toBe("100%")
})
