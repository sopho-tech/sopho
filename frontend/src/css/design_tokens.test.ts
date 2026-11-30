/// <reference types="node" />
import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, test } from "vitest";

type OpaqueColor = { red: number; green: number; blue: number };
type TranslucentColor = OpaqueColor & { alpha: number };

const SOURCE_DIRECTORY = resolve(process.cwd(), "src");

function readSourcesWithExtension(
  fileExtension: string,
): Record<string, string> {
  const sourcesByPath: Record<string, string> = {};
  for (const relativePath of readdirSync(SOURCE_DIRECTORY, {
    recursive: true,
    encoding: "utf8",
  })) {
    if (relativePath.endsWith(fileExtension)) {
      sourcesByPath[`/src/${relativePath}`] = readFileSync(
        resolve(SOURCE_DIRECTORY, relativePath),
        "utf8",
      );
    }
  }
  return sourcesByPath;
}

const stylesheetSources = readSourcesWithExtension(".css");
const componentSources = readSourcesWithExtension(".tsx");

const TOKEN_STYLESHEET_PATH = "/src/css/index.css";
const LIBRARY_PROPERTY_PREFIXES = ["--radix-", "--cmdk-"];
const MINIMUM_TEXT_CONTRAST = 4.5;
const MINIMUM_NON_TEXT_CONTRAST = 3;

const tokenStylesheet = stylesheetSources[TOKEN_STYLESHEET_PATH];

function collectMatches(sourceText: string, pattern: RegExp): string[] {
  return Array.from(sourceText.matchAll(pattern), (match) => match[1]);
}

function templatedCustomPropertyPatterns(): RegExp[] {
  const templatedPatterns: RegExp[] = [];
  for (const componentText of Object.values(componentSources)) {
    for (const templatedDeclaration of componentText.matchAll(
      /`(--[a-z0-9-]*)\$\{[^}]+\}([a-z0-9-]*)`\]?\s*[:=]/g,
    )) {
      templatedPatterns.push(
        new RegExp(
          `^${templatedDeclaration[1]}[a-z0-9]+${templatedDeclaration[2]}$`,
        ),
      );
    }
  }
  return templatedPatterns;
}

function declaredCustomProperties(): Set<string> {
  const declaredNames = new Set<string>();
  for (const stylesheetText of Object.values(stylesheetSources)) {
    for (const declaredName of collectMatches(
      stylesheetText,
      /(--[a-z0-9-]+)\s*:/g,
    )) {
      declaredNames.add(declaredName);
    }
  }
  for (const componentText of Object.values(componentSources)) {
    for (const declaredName of collectMatches(
      componentText,
      /["'](--[a-z0-9-]+)["']\]?\s*[:=]/g,
    )) {
      declaredNames.add(declaredName);
    }
  }
  return declaredNames;
}

function usedCustomPropertiesByFile(): Map<string, string[]> {
  const usedNamesByFile = new Map<string, string[]>();
  for (const [stylesheetPath, stylesheetText] of Object.entries(
    stylesheetSources,
  )) {
    usedNamesByFile.set(
      stylesheetPath,
      collectMatches(stylesheetText, /var\(\s*(--[a-z0-9-]+)\s*[,)]/g),
    );
  }
  for (const [componentPath, componentText] of Object.entries(
    componentSources,
  )) {
    usedNamesByFile.set(componentPath, [
      ...collectMatches(componentText, /var\(\s*(--[a-z0-9-]+)\s*[,)]/g),
      ...collectMatches(
        componentText,
        /getCSSVariable\(\s*["'](--[a-z0-9-]+)["']\s*\)/g,
      ),
    ]);
  }
  return usedNamesByFile;
}

function tokenDeclarations(): Map<string, string> {
  const declarations = new Map<string, string>();
  for (const declaration of tokenStylesheet.matchAll(
    /(--[a-z0-9-]+)\s*:\s*([^;]+);/g,
  )) {
    declarations.set(declaration[1], declaration[2].replace(/\s+/g, " "));
  }
  return declarations;
}

const declarationsByToken = tokenDeclarations();

function resolveTokenValue(tokenName: string): string {
  const declaredValue = declarationsByToken.get(tokenName);
  if (declaredValue === undefined) {
    throw new Error(`${tokenName} is not declared in ${TOKEN_STYLESHEET_PATH}`);
  }
  const aliasedToken = /^var\((--[a-z0-9-]+)\)$/.exec(declaredValue);
  return aliasedToken ? resolveTokenValue(aliasedToken[1]) : declaredValue;
}

function hueToChannel(
  lowerBound: number,
  upperBound: number,
  hueFraction: number,
): number {
  const wrappedHue = (hueFraction + 1) % 1;
  if (wrappedHue < 1 / 6) {
    return lowerBound + (upperBound - lowerBound) * 6 * wrappedHue;
  }
  if (wrappedHue < 1 / 2) return upperBound;
  if (wrappedHue < 2 / 3) {
    return lowerBound + (upperBound - lowerBound) * (2 / 3 - wrappedHue) * 6;
  }
  return lowerBound;
}

function colorOfToken(tokenName: string): TranslucentColor {
  const resolvedValue = resolveTokenValue(tokenName);
  const hslParts =
    /^hsl\(\s*([\d.]+)deg\s+([\d.]+)%\s+([\d.]+)%(?:\s*\/\s*([\d.]+)%)?\s*\)$/.exec(
      resolvedValue,
    );
  if (!hslParts) {
    throw new Error(`${tokenName} resolves to ${resolvedValue}, not hsl()`);
  }
  const hueFraction = Number(hslParts[1]) / 360;
  const saturation = Number(hslParts[2]) / 100;
  const lightness = Number(hslParts[3]) / 100;
  const alpha = hslParts[4] === undefined ? 1 : Number(hslParts[4]) / 100;
  const upperBound =
    lightness < 0.5
      ? lightness * (1 + saturation)
      : lightness + saturation - lightness * saturation;
  const lowerBound = 2 * lightness - upperBound;
  return {
    red: hueToChannel(lowerBound, upperBound, hueFraction + 1 / 3),
    green: hueToChannel(lowerBound, upperBound, hueFraction),
    blue: hueToChannel(lowerBound, upperBound, hueFraction - 1 / 3),
    alpha,
  };
}

function compositeOver(
  foreground: TranslucentColor,
  background: OpaqueColor,
): OpaqueColor {
  return {
    red:
      foreground.alpha * foreground.red +
      (1 - foreground.alpha) * background.red,
    green:
      foreground.alpha * foreground.green +
      (1 - foreground.alpha) * background.green,
    blue:
      foreground.alpha * foreground.blue +
      (1 - foreground.alpha) * background.blue,
  };
}

function relativeLuminance(color: OpaqueColor): number {
  const linearChannel = (channel: number) =>
    channel <= 0.03928 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
  return (
    0.2126 * linearChannel(color.red) +
    0.7152 * linearChannel(color.green) +
    0.0722 * linearChannel(color.blue)
  );
}

function contrastRatio(
  foregroundToken: string,
  backgroundToken: string,
): number {
  const background = colorOfToken(backgroundToken);
  const foreground = compositeOver(colorOfToken(foregroundToken), background);
  const [lighter, darker] = [
    relativeLuminance(foreground),
    relativeLuminance(background),
  ].sort((first, second) => second - first);
  return (lighter + 0.05) / (darker + 0.05);
}

function declarationsOfRule(
  stylesheetText: string,
  ruleSelector: string,
): Map<string, string> {
  const escapedSelector = ruleSelector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const ruleBody = new RegExp(
    `(?:^|\\n)${escapedSelector}\\s*\\{([^}]*)\\}`,
  ).exec(stylesheetText);
  if (!ruleBody) {
    throw new Error(`No rule for ${ruleSelector} was found`);
  }
  const ruleDeclarations = new Map<string, string>();
  for (const declaration of ruleBody[1].matchAll(/([a-z-]+)\s*:\s*([^;]+);/g)) {
    ruleDeclarations.set(declaration[1], declaration[2].trim());
  }
  return ruleDeclarations;
}

function tokenReferencedBy(
  ruleDeclarations: Map<string, string>,
  propertyName: string,
): string {
  const propertyValue = ruleDeclarations.get(propertyName);
  const referencedToken = /^var\((--[a-z0-9-]+)\)$/.exec(propertyValue ?? "");
  if (!referencedToken) {
    throw new Error(`${propertyName} is ${propertyValue}, not a single token`);
  }
  return referencedToken[1];
}

const ACTION_LIST_STYLESHEET_PATH =
  "/src/components/design-system/ActionList/ActionList.module.css";
const SIDEBAR_STYLESHEET_PATH =
  "/src/components/design-system/CollapsibleSidebar/CollapsibleSidebar.module.css";
const BADGE_STYLESHEET_PATH =
  "/src/components/design-system/Badge/Badge.module.css";
const BADGE_VARIANTS = [
  "default",
  "subtle",
  "blue",
  "green",
  "yellow",
  "red",
  "command",
];

const AUTH_PAGE_DIRECTORY = "/src/components/AuthPageLayout/";

function stylesheetsMatching(pattern: RegExp): string[] {
  return Object.entries(stylesheetSources)
    .filter(([, stylesheetText]) => pattern.test(stylesheetText))
    .map(([stylesheetPath]) => stylesheetPath);
}

const OVERLAY_STYLESHEET_PATHS = [
  "/src/components/Dialog/Dialog.module.css",
  "/src/components/design-system/DropdownMenu/DropdownMenu.module.css",
  "/src/components/design-system/Select/Select.module.css",
  "/src/components/design-system/Popover/Popover.module.css",
  "/src/components/design-system/HoverCard/HoverCard.module.css",
  "/src/components/design-system/ToolTip/ToolTip.module.css",
];

const PAGE_SURFACE = "--color-background";
const TABLE_HEADER_SURFACE = "--color-grey-200";
const SETTINGS_SIDEBAR_SURFACE = "--color-primary-100";
const EVERY_SURFACE = [
  PAGE_SURFACE,
  TABLE_HEADER_SURFACE,
  SETTINGS_SIDEBAR_SURFACE,
];

describe("design tokens", () => {
  test("every custom property used in a stylesheet or component is defined", () => {
    const declaredNames = declaredCustomProperties();
    const templatedPatterns = templatedCustomPropertyPatterns();
    const undefinedUses: string[] = [];
    for (const [filePath, usedNames] of usedCustomPropertiesByFile()) {
      for (const usedName of usedNames) {
        const isLibraryProperty = LIBRARY_PROPERTY_PREFIXES.some(
          (libraryPrefix) => usedName.startsWith(libraryPrefix),
        );
        const isTemplatedProperty = templatedPatterns.some((templatedPattern) =>
          templatedPattern.test(usedName),
        );
        if (
          !isLibraryProperty &&
          !isTemplatedProperty &&
          !declaredNames.has(usedName)
        ) {
          undefinedUses.push(`${usedName} in ${filePath}`);
        }
      }
    }
    expect(undefinedUses).toEqual([]);
  });

  test.for([
    ["--color-text", EVERY_SURFACE],
    ["--color-text-secondary", EVERY_SURFACE],
    ["--color-text-tertiary", [PAGE_SURFACE]],
    ["--color-text-placeholder", [PAGE_SURFACE]],
    ["--color-text-error", [PAGE_SURFACE]],
    ["--color-text-warning", [PAGE_SURFACE]],
    ["--color-text-success", [PAGE_SURFACE]],
    [
      "--color-text-on-action",
      [
        "--color-action-primary",
        "--color-action-primary-hover",
        "--color-action-primary-active",
        "--color-action-destructive",
        "--color-action-destructive-hover",
      ],
    ],
  ] as const)(
    "%s meets AA on every surface it sits on",
    ([textToken, surfaceTokens]) => {
      for (const surfaceToken of surfaceTokens) {
        expect(
          contrastRatio(textToken, surfaceToken),
          `${textToken} on ${surfaceToken}`,
        ).toBeGreaterThanOrEqual(MINIMUM_TEXT_CONTRAST);
      }
    },
  );

  test.for(BADGE_VARIANTS)("the %s badge meets AA", (badgeVariant) => {
    const badgeRule = declarationsOfRule(
      stylesheetSources[BADGE_STYLESHEET_PATH],
      `.${badgeVariant}`,
    );
    const textToken = tokenReferencedBy(badgeRule, "color");
    const backgroundToken = tokenReferencedBy(badgeRule, "background-color");

    expect(
      contrastRatio(textToken, backgroundToken),
      `${textToken} on ${backgroundToken}`,
    ).toBeGreaterThanOrEqual(MINIMUM_TEXT_CONTRAST);
  });

  test.for(OVERLAY_STYLESHEET_PATHS)(
    "%s leaves its enter and exit animation to the shared overlay motion module",
    (overlayStylesheetPath) => {
      const overlayStylesheet = stylesheetSources[overlayStylesheetPath];

      expect(overlayStylesheet).not.toMatch(/@keyframes|animation(-name)?\s*:/);
    },
  );

  test("every animation a stylesheet names has its keyframes in the same stylesheet", () => {
    const animationsWithoutKeyframes: string[] = [];
    for (const [stylesheetPath, stylesheetText] of Object.entries(
      stylesheetSources,
    )) {
      for (const animationName of collectMatches(
        stylesheetText,
        /animation(?:-name)?\s*:\s*([a-zA-Z_][\w-]*)/g,
      )) {
        if (
          animationName !== "none" &&
          !stylesheetText.includes(`@keyframes ${animationName}`)
        ) {
          animationsWithoutKeyframes.push(
            `${animationName} in ${stylesheetPath}`,
          );
        }
      }
    }
    expect(animationsWithoutKeyframes).toEqual([]);
  });

  test("no stylesheet transitions every property at once", () => {
    expect(stylesheetsMatching(/transition\s*:\s*all\b/)).toEqual([]);
  });

  test("no stylesheet outside the auth page paints a gradient", () => {
    expect(
      stylesheetsMatching(/background(-image)?\s*:[^;]*gradient/).filter(
        (stylesheetPath) => !stylesheetPath.startsWith(AUTH_PAGE_DIRECTORY),
      ),
    ).toEqual([]);
  });

  test("no stylesheet outside the token file hardcodes a colour", () => {
    expect(
      stylesheetsMatching(/#[0-9a-fA-F]{3,8}\b|\b(rgb|hsl)a?\(/).filter(
        (stylesheetPath) => stylesheetPath !== TOKEN_STYLESHEET_PATH,
      ),
    ).toEqual([]);
  });

  test("no stylesheet draws a hairline in an opaque grey", () => {
    expect(
      stylesheetsMatching(
        /var\(--border-width-thin\)[^;]*var\(--color-grey-\d+\)/,
      ),
    ).toEqual([]);
  });

  test("no rule pairs a border with a shadow that already carries a hairline", () => {
    const doubledEdges: string[] = [];
    for (const [stylesheetPath, stylesheetText] of Object.entries(
      stylesheetSources,
    )) {
      for (const ruleBody of collectMatches(stylesheetText, /\{([^{}]*)\}/g)) {
        if (
          /box-shadow:\s*var\(--shadow-(md|lg|xl)\)/.test(ruleBody) &&
          /(^|\s)border:\s*var\(/.test(ruleBody)
        ) {
          doubledEdges.push(stylesheetPath);
        }
      }
    }
    expect(doubledEdges).toEqual([]);
  });

  test("no focus rule draws its outline in a palette colour", () => {
    expect(
      stylesheetsMatching(
        /:focus(-visible)?\s*\{[^}]*outline:[^;]*var\(--color-(blue|primary|grey)-\d+\)/,
      ),
    ).toEqual([]);
  });

  test("text on a selected action list row meets AA", () => {
    const actionListStylesheet = stylesheetSources[ACTION_LIST_STYLESHEET_PATH];
    const selectedFill = tokenReferencedBy(
      declarationsOfRule(
        actionListStylesheet,
        '.rowButton[aria-current="true"]',
      ),
      "background-color",
    );
    for (const selectedTextSelector of [
      '.rowButton[aria-current="true"] .description',
      '.rowButton[aria-current="true"] .trailing',
    ]) {
      const textToken = tokenReferencedBy(
        declarationsOfRule(actionListStylesheet, selectedTextSelector),
        "color",
      );
      expect(
        contrastRatio(textToken, selectedFill),
        `${textToken} on ${selectedFill}`,
      ).toBeGreaterThanOrEqual(MINIMUM_TEXT_CONTRAST);
    }
    expect(
      contrastRatio("--color-focus-ring", selectedFill),
    ).toBeGreaterThanOrEqual(MINIMUM_NON_TEXT_CONTRAST);
  });

  test("the focus outline on the active sidebar row is visible on its fill", () => {
    const sidebarStylesheet = stylesheetSources[SIDEBAR_STYLESHEET_PATH];
    const activeFill = tokenReferencedBy(
      declarationsOfRule(sidebarStylesheet, '.row[data-active="true"]'),
      "background-color",
    );
    const activeOutline = tokenReferencedBy(
      declarationsOfRule(
        sidebarStylesheet,
        '.row[data-active="true"]:focus-visible',
      ),
      "outline-color",
    );

    expect(contrastRatio(activeOutline, activeFill)).toBeGreaterThanOrEqual(
      MINIMUM_NON_TEXT_CONTRAST,
    );
  });

  test("the focus ring is visible on every surface", () => {
    for (const surfaceToken of EVERY_SURFACE) {
      expect(
        contrastRatio("--color-focus-ring", surfaceToken),
        `focus ring on ${surfaceToken}`,
      ).toBeGreaterThanOrEqual(MINIMUM_NON_TEXT_CONTRAST);
    }
  });
});
