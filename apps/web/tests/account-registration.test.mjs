import assert from 'node:assert/strict';
import test from 'node:test';
import { validateRegistrationStep } from '../src/lib/account-registration.ts';

const valid = {
  step: 1,
  password: 'uma senha longa',
  confirmation: 'uma senha longa',
  displayName: 'Bruno',
  provider: null,
  ageConfirmed: false,
  termsAccepted: false,
};

test('confere senhas antes de avançar', () => {
  assert.equal(validateRegistrationStep(valid), null);
  assert.equal(
    validateRegistrationStep({ ...valid, confirmation: 'outra senha' }),
    'password_mismatch',
  );
});

test('exige idade, termos e nome no cadastro por e-mail', () => {
  const profile = { ...valid, step: 2 };
  assert.equal(validateRegistrationStep(profile), 'age_required');
  assert.equal(
    validateRegistrationStep({ ...profile, ageConfirmed: true }),
    'terms_required',
  );
  assert.equal(
    validateRegistrationStep({
      ...profile,
      ageConfirmed: true,
      termsAccepted: true,
      displayName: ' ',
    }),
    'name_required',
  );
  assert.equal(
    validateRegistrationStep({
      ...profile,
      ageConfirmed: true,
      termsAccepted: true,
    }),
    null,
  );
});

test('provedores exigem consentimento e usam o nome do provedor', () => {
  const profile = { ...valid, step: 2, provider: 'google', displayName: '' };
  assert.equal(validateRegistrationStep(profile), 'age_required');
  assert.equal(
    validateRegistrationStep({
      ...profile,
      ageConfirmed: true,
      termsAccepted: true,
    }),
    null,
  );
});
