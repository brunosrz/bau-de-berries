export type RegistrationIssue =
  'password_mismatch' | 'age_required' | 'terms_required' | 'name_required';

export function validateRegistrationStep(input: {
  step: number;
  password: string;
  confirmation: string;
  displayName: string;
  provider: 'google' | 'github' | null;
  ageConfirmed: boolean;
  termsAccepted: boolean;
}): RegistrationIssue | null {
  if (input.step === 1) {
    return input.password === input.confirmation ? null : 'password_mismatch';
  }
  if (!input.ageConfirmed) return 'age_required';
  if (!input.termsAccepted) return 'terms_required';
  if (!input.provider && !input.displayName.trim()) return 'name_required';
  return null;
}
