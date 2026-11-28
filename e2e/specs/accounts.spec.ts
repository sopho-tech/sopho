import { randomUUID } from "node:crypto";
import type {
  APIRequestContext,
  Browser,
  BrowserContext,
  Page,
} from "@playwright/test";
import { inviteToTenant, signUpFromInvitation } from "e2e/support/api";
import {
  API_ROUTES,
  DEMO_CANVAS_NAME,
  DEMO_DASHBOARD_CHART_NAME,
  DEMO_SUGGESTED_QUESTION,
  INVITATION_LINK_PATH,
  INVITATION_SUBJECT,
  INVITED_ROLE,
  INVITED_ROLE_DISPLAY_NAME,
  REDUCED_MOTION_CONTEXT_OPTIONS,
  INVITEE_EMAIL_DOMAIN,
  INVITEE_PASSWORD,
  MOCK_IDENTITY_CLAIMS_FIELD,
  MOCK_IDENTITY_SUBJECT_FIELD,
  MOCK_IDENTITY_SUBMIT_LABEL,
  ORDER_STATUS_NARRATION,
  PASSWORD_RESET_SUBJECT,
  RESET_LINK_PATH,
  RESET_PASSWORD,
  RESET_REQUESTED_MESSAGE,
  SELF_SERVE_TENANT_LIMIT_MESSAGE,
  SINGLE_SIGN_ON_PROVIDER_DISPLAY_NAME,
  TENANT_SUSPENDED_MESSAGE,
} from "e2e/support/constants";
import { expect, test } from "e2e/support/fixtures";
import { linkInEmail, tokenInLink, waitForEmail } from "e2e/support/mailbox";
import {
  APP_URLS,
  TENANT_HOME_URL_PATTERN,
  tenantUrl,
} from "e2e/support/navigation";

type Person = {
  email: string;
  fullName: string;
};

function newPerson(label: string): Person {
  return {
    email: `${label}-${randomUUID().slice(0, 8)}@${INVITEE_EMAIL_DOMAIN}`,
    fullName: `${label} person`,
  };
}

function tenantHomeUrl(tenantId: string): RegExp {
  return new RegExp(`/t/${tenantId}/?$`);
}

async function openVisitorPage(
  browser: Browser,
  baseURL: string | undefined,
): Promise<{ context: BrowserContext; page: Page }> {
  const context = await browser.newContext({
    baseURL,
    ...REDUCED_MOTION_CONTEXT_OPTIONS,
  });
  return { context, page: await context.newPage() };
}

async function createPasswordAccount(
  adminRequest: APIRequestContext,
  visitorRequest: APIRequestContext,
  tenantId: string,
  person: Person,
): Promise<void> {
  await inviteToTenant(adminRequest, tenantId, person.email, INVITED_ROLE);
  const invitation = await waitForEmail(
    adminRequest,
    person.email,
    INVITATION_SUBJECT,
  );
  await signUpFromInvitation(
    visitorRequest,
    tokenInLink(linkInEmail(invitation, INVITATION_LINK_PATH)),
    person.fullName,
    INVITEE_PASSWORD,
  );
}

async function signInWithPassword(
  page: Page,
  email: string,
  password: string,
): Promise<void> {
  await page.goto(APP_URLS.SIGN_IN);
  await page.getByLabel("Email", { exact: true }).fill(email);
  await page.getByLabel("Password", { exact: true }).fill(password);
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
}

async function signInAtIdentityProvider(
  page: Page,
  subject: string,
  person: Person,
): Promise<void> {
  await page
    .locator(`input[name="${MOCK_IDENTITY_SUBJECT_FIELD}"]`)
    .fill(subject);
  await page.locator(`textarea[name="${MOCK_IDENTITY_CLAIMS_FIELD}"]`).fill(
    JSON.stringify({
      email: person.email,
      email_verified: true,
      name: person.fullName,
    }),
  );
  await page.getByRole("button", { name: MOCK_IDENTITY_SUBMIT_LABEL }).click();
}

test("a new person joins from the emailed link", async ({
  signedInPage,
  tenantId,
  browser,
  baseURL,
}) => {
  const newcomer = newPerson("newcomer");
  await signedInPage.goto(tenantUrl(tenantId, APP_URLS.MEMBERS));
  await signedInPage
    .getByRole("button", { name: "Invite", exact: true })
    .click();
  await signedInPage
    .getByRole("textbox", { name: "Email" })
    .fill(newcomer.email);
  await signedInPage.getByRole("combobox", { name: "Role" }).click();
  await signedInPage
    .getByRole("option", { name: new RegExp(`^${INVITED_ROLE_DISPLAY_NAME}`) })
    .click();
  await signedInPage.getByRole("button", { name: "Send invitation" }).click();
  await expect(
    signedInPage.getByText(
      `Invited ${newcomer.email}. Sopho is emailing them a link to join.`,
    ),
  ).toBeVisible();

  const invitation = await waitForEmail(
    signedInPage.request,
    newcomer.email,
    INVITATION_SUBJECT,
  );
  const visitor = await openVisitorPage(browser, baseURL);
  await visitor.page.goto(linkInEmail(invitation, INVITATION_LINK_PATH));
  await visitor.page.getByPlaceholder("Full name").fill(newcomer.fullName);
  await visitor.page
    .getByPlaceholder("Choose a password")
    .fill(INVITEE_PASSWORD);
  await visitor.page.getByRole("button", { name: "Create account" }).click();
  await expect(visitor.page).toHaveURL(tenantHomeUrl(tenantId));
  await visitor.context.close();

  await signedInPage.goto(tenantUrl(tenantId, APP_URLS.MEMBERS));
  await expect(
    signedInPage.getByRole("row", { name: newcomer.email }),
  ).toContainText(INVITED_ROLE_DISPLAY_NAME);
});

test("forgot password emails a link that sets a new password", async ({
  signedInPage,
  tenantId,
  browser,
  baseURL,
}) => {
  const forgetful = newPerson("forgetful");
  const visitor = await openVisitorPage(browser, baseURL);
  await createPasswordAccount(
    signedInPage.request,
    visitor.page.request,
    tenantId,
    forgetful,
  );
  await visitor.context.clearCookies();

  await visitor.page.goto(APP_URLS.SIGN_IN);
  await visitor.page.getByRole("button", { name: "Forgot password?" }).click();
  await visitor.page.getByPlaceholder("email").fill(forgetful.email);
  await visitor.page.getByRole("button", { name: "Send reset link" }).click();
  await expect(visitor.page.getByText(RESET_REQUESTED_MESSAGE)).toBeVisible();

  const resetEmail = await waitForEmail(
    signedInPage.request,
    forgetful.email,
    PASSWORD_RESET_SUBJECT,
  );
  await visitor.page.goto(linkInEmail(resetEmail, RESET_LINK_PATH));
  await visitor.page.getByPlaceholder("New password").fill(RESET_PASSWORD);
  await visitor.page
    .getByRole("button", { name: "Choose new password" })
    .click();
  await visitor.page.getByRole("button", { name: "Sign in" }).click();
  await expect(visitor.page).toHaveURL(APP_URLS.SIGN_IN);

  const rejectedSignIn = visitor.page.waitForResponse(
    (response) =>
      response.url().endsWith(API_ROUTES.SESSION) &&
      response.request().method() === "POST",
  );
  await signInWithPassword(visitor.page, forgetful.email, INVITEE_PASSWORD);
  expect((await rejectedSignIn).status()).toBe(401);
  await signInWithPassword(visitor.page, forgetful.email, RESET_PASSWORD);
  await expect(visitor.page).toHaveURL(tenantHomeUrl(tenantId));
  await visitor.context.close();
});

test("connecting single sign-on from the profile, then signing in with it", async ({
  signedInPage,
  tenantId,
  browser,
  baseURL,
}) => {
  const connector = newPerson("connector");
  const subject = `connector-subject-${randomUUID()}`;
  const visitor = await openVisitorPage(browser, baseURL);
  await createPasswordAccount(
    signedInPage.request,
    visitor.page.request,
    tenantId,
    connector,
  );

  await visitor.page.goto(APP_URLS.PROFILE);
  await visitor.page
    .getByRole("row", { name: SINGLE_SIGN_ON_PROVIDER_DISPLAY_NAME })
    .getByRole("button", { name: "Connect" })
    .click();
  await signInAtIdentityProvider(visitor.page, subject, connector);
  await expect(
    visitor.page.getByText(
      `${SINGLE_SIGN_ON_PROVIDER_DISPLAY_NAME} is connected. You can now sign in with it.`,
    ),
  ).toBeVisible();
  await expect(
    visitor.page.getByRole("row", {
      name: SINGLE_SIGN_ON_PROVIDER_DISPLAY_NAME,
    }),
  ).toContainText(`Connected as ${connector.email}`);

  await visitor.page.getByRole("button", { name: "Sign Out" }).click();
  await expect(visitor.page).toHaveURL(APP_URLS.SIGN_IN);
  await visitor.page
    .getByRole("button", {
      name: SINGLE_SIGN_ON_PROVIDER_DISPLAY_NAME,
      exact: true,
    })
    .click();
  await signInAtIdentityProvider(visitor.page, subject, connector);
  await expect(visitor.page).toHaveURL(tenantHomeUrl(tenantId));
  await visitor.context.close();
});

test("a new person signs in with single sign-on and creates their own tenants", async ({
  browser,
  baseURL,
}) => {
  const founder = newPerson("founder");
  const visitor = await openVisitorPage(browser, baseURL);
  await visitor.page.goto(APP_URLS.SIGN_IN);
  await visitor.page
    .getByRole("button", {
      name: SINGLE_SIGN_ON_PROVIDER_DISPLAY_NAME,
      exact: true,
    })
    .click();
  await signInAtIdentityProvider(
    visitor.page,
    `founder-subject-${randomUUID()}`,
    founder,
  );

  await expect(visitor.page.getByLabel("Enter tenant name")).toBeVisible();
  await visitor.page.getByLabel("Enter tenant name").fill("Founder Analytics");
  await visitor.page
    .getByRole("button", { name: "Create tenant", exact: true })
    .click();
  await expect(visitor.page).toHaveURL(TENANT_HOME_URL_PATTERN);
  const firstTenantUrl = visitor.page.url();

  await visitor.page
    .getByRole("button", { name: "Tenant: Founder Analytics" })
    .click();
  await visitor.page.getByRole("menuitem", { name: "Create a tenant" }).click();
  await visitor.page
    .getByRole("dialog")
    .getByLabel("Name", { exact: true })
    .fill("Founder Side Project");
  await visitor.page
    .getByRole("dialog")
    .getByRole("button", { name: "Create tenant", exact: true })
    .click();
  await expect(visitor.page).toHaveURL(TENANT_HOME_URL_PATTERN);
  await expect(visitor.page).not.toHaveURL(firstTenantUrl);

  await visitor.page
    .getByRole("button", { name: "Tenant: Founder Side Project" })
    .click();
  await expect(
    visitor.page.getByRole("menuitemradio", { name: "Founder Analytics" }),
  ).toBeVisible();
  await expect(
    visitor.page.getByRole("menuitem", { name: "Create a tenant" }),
  ).toHaveCount(0);
  await visitor.page.keyboard.press("Escape");

  await visitor.page.goto("/onboarding");
  await expect(
    visitor.page.getByText(SELF_SERVE_TENANT_LIMIT_MESSAGE),
  ).toBeVisible();
  await visitor.context.close();
});

test("a new person finds the demo dashboard and gets an answer without adding an AI key", async ({
  browser,
  baseURL,
}) => {
  const explorer = newPerson("explorer");
  const visitor = await openVisitorPage(browser, baseURL);
  await visitor.page.goto(APP_URLS.SIGN_IN);
  await visitor.page
    .getByRole("button", {
      name: SINGLE_SIGN_ON_PROVIDER_DISPLAY_NAME,
      exact: true,
    })
    .click();
  await signInAtIdentityProvider(
    visitor.page,
    `explorer-subject-${randomUUID()}`,
    explorer,
  );
  await visitor.page.getByLabel("Enter tenant name").fill("Explorer Analytics");
  await visitor.page
    .getByRole("button", { name: "Create tenant", exact: true })
    .click();
  await expect(visitor.page).toHaveURL(TENANT_HOME_URL_PATTERN);
  const explorerTenantUrl = visitor.page.url();

  await visitor.page
    .getByRole("heading", { name: DEMO_CANVAS_NAME, exact: true })
    .click();
  await visitor.page.getByRole("tab").last().click();
  await expect(visitor.page).toHaveURL(/\/dashboard$/);
  await expect(
    visitor.page.getByRole("heading", {
      name: DEMO_DASHBOARD_CHART_NAME,
      exact: true,
    }),
  ).toBeVisible();

  await visitor.page.goto(
    `${new URL(explorerTenantUrl).pathname.replace(/\/$/, "")}${APP_URLS.NEW_CONVERSATION}`,
  );
  await visitor.page
    .getByText(DEMO_SUGGESTED_QUESTION, { exact: true })
    .click();
  const composer = visitor.page.getByRole("textbox", {
    name: "Ask anything about your data",
  });
  await expect(composer).toHaveText(DEMO_SUGGESTED_QUESTION);
  await composer.press("Enter");

  await expect(visitor.page.getByText(ORDER_STATUS_NARRATION)).toBeVisible();
  await visitor.context.close();
});

test("a platform administrator suspends and restores a tenant", async ({
  signedInPage,
  browser,
  baseURL,
}) => {
  const founder = newPerson("suspended-founder");
  const tenantName = `Suspendable ${randomUUID().slice(0, 8)}`;
  const visitor = await openVisitorPage(browser, baseURL);
  await visitor.page.goto(APP_URLS.SIGN_IN);
  await visitor.page
    .getByRole("button", {
      name: SINGLE_SIGN_ON_PROVIDER_DISPLAY_NAME,
      exact: true,
    })
    .click();
  await signInAtIdentityProvider(
    visitor.page,
    `suspended-founder-subject-${randomUUID()}`,
    founder,
  );
  await visitor.page.getByLabel("Enter tenant name").fill(tenantName);
  await visitor.page
    .getByRole("button", { name: "Create tenant", exact: true })
    .click();
  await expect(visitor.page).toHaveURL(TENANT_HOME_URL_PATTERN);
  const founderTenantUrl = visitor.page.url();

  await signedInPage.goto(APP_URLS.PLATFORM_TENANTS);
  const tenantRow = signedInPage.getByRole("row", { name: tenantName });
  await expect(tenantRow.getByText("Active", { exact: true })).toBeVisible();
  await tenantRow
    .getByRole("button", { name: `Tenant actions for ${tenantName}` })
    .click();
  await signedInPage.getByRole("menuitem", { name: "Suspend" }).click();
  await signedInPage
    .getByRole("dialog")
    .getByRole("button", { name: "Suspend" })
    .click();
  await expect(tenantRow.getByText("Suspended", { exact: true })).toBeVisible();

  await visitor.page.goto(founderTenantUrl);
  await expect(visitor.page.getByText(TENANT_SUSPENDED_MESSAGE)).toBeVisible();
  await expect(
    visitor.page.getByRole("button", { name: `Tenant: ${tenantName}` }),
  ).toBeHidden();

  await tenantRow
    .getByRole("button", { name: `Tenant actions for ${tenantName}` })
    .click();
  await signedInPage.getByRole("menuitem", { name: "Restore" }).click();
  await signedInPage
    .getByRole("dialog")
    .getByRole("button", { name: "Restore" })
    .click();
  await expect(tenantRow.getByText("Active", { exact: true })).toBeVisible();

  await visitor.page.goto(founderTenantUrl);
  await expect(
    visitor.page.getByRole("button", { name: `Tenant: ${tenantName}` }),
  ).toBeVisible();
  await visitor.context.close();
});
