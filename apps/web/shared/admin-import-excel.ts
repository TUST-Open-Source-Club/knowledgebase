import * as XLSX from 'xlsx';

export interface TemporaryPasswordEntry {
  email: string;
  password: string;
}

const HEADER_EMAIL_LABELS = ['email', 'e-mail', '邮箱'];
const HEADER_PASSWORD_LABELS = ['password', '密码'];

/**
 * 将导入接口返回的临时密码回填到原工作表，保持真实起止偏移并扩展 `!ref`。
 */
export function fillImportTemporaryPasswords(
  sheet: XLSX.WorkSheet,
  temporaryPasswords: readonly TemporaryPasswordEntry[]
): void {
  if (temporaryPasswords.length === 0) return;

  const passwords = new Map(
    temporaryPasswords.map((item) => [item.email.trim().toLowerCase(), item.password])
  );
  const range = XLSX.utils.decode_range(sheet['!ref'] ?? 'A1');
  const rows = XLSX.utils.sheet_to_json<unknown[]>(sheet, {
    header: 1,
    defval: '',
    blankrows: true,
  });

  const firstNonEmptyIndex = rows.findIndex(
    (row) => String(row[0] ?? '').trim() !== '' || String(row[1] ?? '').trim() !== ''
  );
  if (firstNonEmptyIndex === -1) return;

  let passwordColumn = 2;
  let startRow = firstNonEmptyIndex;
  const header = (rows[firstNonEmptyIndex] ?? []).map((cell) =>
    String(cell ?? '')
      .trim()
      .toLowerCase()
  );
  if (HEADER_EMAIL_LABELS.includes(header[0] ?? '')) {
    const passwordIndex = header.findIndex((cell) => HEADER_PASSWORD_LABELS.includes(cell));
    passwordColumn = passwordIndex === -1 ? 2 : passwordIndex;
    startRow = firstNonEmptyIndex + 1;
  }

  let updated = false;
  for (let index = startRow; index < rows.length; index += 1) {
    const row = rows[index] ?? [];
    const email = String(row[0] ?? '')
      .trim()
      .toLowerCase();
    const password = passwords.get(email);
    if (!password) continue;

    const targetRow = range.s.r + index;
    const targetCol = range.s.c + passwordColumn;
    const address = XLSX.utils.encode_cell({ r: targetRow, c: targetCol });
    const previous = sheet[address] as { s?: unknown } | undefined;
    sheet[address] = { ...(previous?.s ? { s: previous.s } : {}), t: 's', v: password };
    range.e.r = Math.max(range.e.r, targetRow);
    range.e.c = Math.max(range.e.c, targetCol);
    updated = true;
  }

  if (updated) {
    sheet['!ref'] = XLSX.utils.encode_range(range);
  }
}
