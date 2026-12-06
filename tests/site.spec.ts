import { expect, test, type Page } from '@playwright/test';

/** Collects console warnings and errors, and uncaught exceptions. */
function problems(page: Page): string[] {
  const found: string[] = [];
  page.on('console', (m) => {
    if (m.type() === 'warning' || m.type() === 'error') found.push(`${m.type()}: ${m.text()}`);
  });
  page.on('pageerror', (e) => found.push(`exception: ${e.message}`));
  return found;
}

/** A fingerprint of what a canvas shows. */
function snapshot(page: Page, selector: string): Promise<string> {
  return page.locator(selector).evaluate((c: HTMLCanvasElement) => c.toDataURL());
}

const hero = '[data-hero-canvas]';
/** Visible once the runtime has started. */
const controls = '[data-illustration] .controls';

test.describe('with the runtime', () => {
  test('starts without problems and reveals its controls', async ({ page }) => {
    const found = problems(page);
    await page.goto('/');
    await expect(page.locator(controls).first()).toBeVisible();
    await expect(page.locator('[data-thread-path]').first()).toHaveAttribute('pathLength', /^\d/);
    expect(found).toEqual([]);
  });

  test('the statement rises into place when the page opens', async ({ page }) => {
    await page.goto('/');
    await expect(page.locator(controls).first()).toBeVisible();
    const rising = () =>
      page
        .locator('[data-statement-letters] span')
        .evaluateAll((letters) =>
          letters.some((l) => Number(getComputedStyle(l).opacity) < 0.95),
        );
    // The entrance takes 4.5 seconds: letters arrive, then all have arrived.
    await expect.poll(rising).toBe(true);
    await expect.poll(rising, { timeout: 8000 }).toBe(false);
  });

  test('asking for reduced motion stops the opening, and allowing it resumes', async ({ page }) => {
    await page.goto('/');
    await expect(page.locator(controls).first()).toBeVisible();
    const first = await snapshot(page, hero);
    await expect.poll(() => snapshot(page, hero)).not.toBe(first);

    await page.emulateMedia({ reducedMotion: 'reduce' });
    // The change takes effect on a later frame: wait until the opening holds still.
    let still = '';
    await expect
      .poll(async () => {
        still = await snapshot(page, hero);
        await page.waitForTimeout(300);
        return (await snapshot(page, hero)) === still;
      })
      .toBe(true);

    await page.emulateMedia({ reducedMotion: 'no-preference' });
    await expect.poll(() => snapshot(page, hero)).not.toBe(still);
  });

  test('a toggle reports its state', async ({ page }) => {
    await page.goto('/');
    const cancel = page.locator('[data-illustration="waves"] [data-action="cancellation"]');
    await expect(cancel).toHaveAttribute('aria-pressed', 'false');
    await cancel.click();
    await expect(cancel).toHaveAttribute('aria-pressed', 'true');
    await expect(cancel).toHaveText('Hide where they cancel');
  });

  test('each illustration can run again', async ({ page }) => {
    const found = problems(page);
    await page.goto('/');
    for (const name of ['lorenz', 'search', 'parse']) {
      const figure = page.locator(`[data-illustration="${name}"]`);
      await figure.scrollIntoViewIfNeeded();
      const before = await snapshot(page, `[data-illustration="${name}"] canvas`);
      await figure.locator('[data-action="again"]').click();
      await expect
        .poll(() => snapshot(page, `[data-illustration="${name}"] canvas`))
        .not.toBe(before);
    }
    expect(found).toEqual([]);
  });

  test('the thread is drawn as the page scrolls', async ({ page }) => {
    await page.goto('/');
    const path = page.locator('[data-thread-path]').first();
    await expect(path).toHaveAttribute('pathLength', /^\d/);
    const offset = async () => Number(await path.getAttribute('stroke-dashoffset'));
    const atTop = await offset();
    await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight / 2));
    await expect.poll(offset).toBeLessThan(atTop);
  });
});

test.describe('with reduced motion', () => {
  test.use({ reducedMotion: 'reduce' });

  test('everything is shown complete and still', async ({ page }) => {
    await page.goto('/');
    await expect(page.locator(controls).first()).toBeVisible();
    await expect(page.locator('[data-thread-path]').first()).toHaveAttribute(
      'stroke-dashoffset',
      '0.0',
    );
    const still = await snapshot(page, hero);
    await page.waitForTimeout(300);
    expect(await snapshot(page, hero)).toBe(still);
  });

  test('controls show their result at once', async ({ page }) => {
    await page.goto('/');
    await expect(page.locator(controls).first()).toBeVisible();
    for (const name of ['lorenz', 'waves']) {
      const figure = page.locator(`[data-illustration="${name}"]`);
      await figure.scrollIntoViewIfNeeded();
      await figure.locator('[data-action="again"], [data-action="play"]').click();
      const canvas = `[data-illustration="${name}"] canvas`;
      await page.waitForTimeout(100);
      const shown = await snapshot(page, canvas);
      await page.waitForTimeout(400);
      expect(await snapshot(page, canvas), name).toBe(shown);
    }
  });
});

test.describe('without JavaScript', () => {
  test.use({ javaScriptEnabled: false });

  test('the page is complete and readable', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByRole('heading', { level: 1 })).toHaveAccessibleName(
      'To fight for all beauty of this world.',
    );
    await expect(page.getByRole('heading', { level: 2 })).toHaveCount(4);
    await expect(page.locator('[data-runtime-only]').first()).toBeHidden();
  });

  test('the brand carries the Half-turn mark, and so does the icon', async ({ page }) => {
    await page.goto('/');
    await expect(page.locator('.brand .mark')).toHaveCount(3);
    // The mark is drawn as the N of "Nentio"; a hidden N keeps the brand's text whole.
    await expect(page.locator('.brand')).toHaveText(Array(3).fill('Nentio Lab'));
    await expect(page.locator('.hdr .brand')).toHaveText('Nentio Lab', { useInnerText: true });
    for (const brand of await page.locator('.hdr .brand, footer .brand').all()) {
      await expect(brand).toHaveAccessibleName('Nentio Lab');
    }
    for (const [type, mime] of [
      ['[type="image/svg+xml"]', 'image/svg+xml'],
      ['[sizes]', 'image/'],
    ]) {
      const href = await page.locator(`link[rel="icon"]${type}`).getAttribute('href');
      const response = await page.request.get(href ?? '');
      expect(response.ok()).toBe(true);
      expect(response.headers()['content-type']).toContain(mime);
    }
  });

  test('the contact address is a mail link', async ({ page }) => {
    await page.goto('/');
    const contact = page.locator('footer a[href^="mailto:"]');
    await expect(contact).toHaveText('w3lt@nent.io');
    await expect(contact).toHaveAttribute('href', 'mailto:w3lt@nent.io');
  });
});

test.describe('on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 } });

  test('the menu opens and closes from the keyboard', async ({ page }) => {
    await page.goto('/');
    const open = page.locator('.hdr .menu-btn');
    await expect(open).toBeVisible();
    await open.focus();
    await page.keyboard.press('Enter');
    const menu = page.locator('#menu');
    await expect(menu).toBeVisible();
    await expect(menu.getByRole('link', { name: 'Research' })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(menu).toBeHidden();
  });
});

test.describe('the Projects page', () => {
  test('lists each project by name, with where it lives', async ({ page }) => {
    const found = problems(page);
    await page.goto('/projects/');
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Projects');
    await expect(page.getByRole('heading', { level: 2 })).toHaveText([
      'Rin',
      'Rinee',
      'Rinora',
      'Rintria',
    ]);
    await expect(page.locator('.pj-count')).toHaveText('4 projects, by name');
    for (const [name, repository] of [
      ['Rin', 'https://github.com/w3lt/rin'],
      ['Rinee', 'https://github.com/w3lt/rinee'],
      ['Rinora', 'https://github.com/nentio/rinora'],
      ['Rintria', 'https://github.com/nentio/rintria'],
    ]) {
      await expect(page.getByRole('link', { name: `Source: ${name}`, exact: true })).toHaveAttribute(
        'href',
        repository,
      );
    }
    // Nothing on the page is drawn by the runtime, so it is not loaded.
    await expect(page.locator('script[src]')).toHaveCount(0);
    expect(found).toEqual([]);
  });

  test('the header marks it as the current page', async ({ page }) => {
    await page.goto('/projects/');
    const current = page.locator('.hdr .nav a[aria-current="page"]');
    await expect(current).toHaveText('Projects');
  });
});

test.describe('links to the Projects page', () => {
  test('the header and Further lead to it, and Philosophy is no longer offered', async ({ page }) => {
    await page.goto('/');
    for (const nav of [
      page.locator('.hdr .nav'),
      page.locator('#menu'),
      page.locator('.close-grid'),
    ]) {
      await expect(nav.getByRole('link', { name: /Philosophy/, includeHidden: true })).toHaveCount(0);
      const projects = nav.getByRole('link', { name: /^Projects/, includeHidden: true });
      await expect(projects).toHaveAttribute('href', '/projects/');
    }
    await page.locator('.close-grid').getByRole('link', { name: /^Projects/ }).click();
    await expect(page).toHaveURL(/\/projects\/$/);
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Projects');
  });
});
