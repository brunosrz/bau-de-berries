import {useState} from 'react'
import {View, useWindowDimensions} from 'react-native'
import {Trans, useLingui} from '@lingui/react/macro'

import {socialRequest} from '#/lib/baudeberries'
import {useSessionApi} from '#/state/session'
import {atoms as a, web, android} from '#/alf'
import {Button, ButtonText} from '#/components/Button'
import * as Dialog from '#/components/Dialog'
import {PasswordField} from '#/components/forms/PasswordField'
import {ErrorMessage} from '#/view/com/util/error/ErrorMessage'
import * as Toast from '#/components/Toast'
import {Text} from '#/components/Typography'
import * as TextField from '#/components/forms/TextField'

export function ChangePasswordDialog({control}: {control: Dialog.DialogControlProps}) {
  const {height} = useWindowDimensions()
  const {t} = useLingui()
  const {logoutCurrentAccount} = useSessionApi()
  const [currentPassword, setCurrentPassword] = useState('')
  const [password, setPassword] = useState('')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  async function changePassword() {
    if (!currentPassword || password.length < 12) {
      setError(t`Password must be at least 12 characters long.`)
      return
    }
    setBusy(true)
    setError('')
    try {
      const {accountSession} = await socialRequest<import('@baudeberries/types/graphql').SocialSessionQuery>('SocialSession')
      if (!accountSession.account || !accountSession.csrfToken) throw new Error('UNAUTHENTICATED')
      await socialRequest('SocialGraph', {
        method: 'account.changePassword', input: {currentPassword, password},
      }, accountSession.csrfToken)
      setCurrentPassword('')
      setPassword('')
      control.close(() => {
        logoutCurrentAccount('Settings')
        Toast.show(t`Password successfully reset. Please sign in with your new password.`, {type: 'success'})
      })
    } catch (e) {
      setError(e instanceof Error && e.message === 'INVALID_PASSWORD'
        ? t`Invalid password.`
        : t`Unable to change password. Please try again.`)
    } finally {
      setBusy(false)
    }
  }

  return (
    <Dialog.Outer control={control} preventDismiss={busy} nativeOptions={android({minHeight: height / 2})}>
      <Dialog.Handle />
      <Dialog.ScrollableInner label={t`Change password dialog`} style={web({maxWidth: 400})}>
        <View style={[a.gap_lg]}>
          <Text style={[a.font_bold, a.text_2xl]}><Trans>Change your password</Trans></Text>
          {error ? <ErrorMessage message={error} /> : null}
          <View>
            <TextField.LabelText><Trans>Current password</Trans></TextField.LabelText>
            <PasswordField label={t`Current password`} value={currentPassword}
              onChangeText={setCurrentPassword} autoComplete="current-password" />
          </View>
          <View>
            <TextField.LabelText><Trans>New password</Trans></TextField.LabelText>
            <PasswordField label={t`New password`} value={password}
              onChangeText={setPassword} autoComplete="new-password" passwordRules="minlength: 12;" />
          </View>
          <Text style={[a.text_md]}><Trans>Changing your password will sign you out. You’ll need to sign in again with your new password.</Trans></Text>
          <Button label={t`Change password`} color="primary" size="large" disabled={busy}
            onPress={() => void changePassword()}><ButtonText><Trans>Change password</Trans></ButtonText></Button>
          <Button label={t`Cancel`} color="secondary" size="large" disabled={busy}
            onPress={() => control.close()}><ButtonText><Trans>Cancel</Trans></ButtonText></Button>
        </View>
      </Dialog.ScrollableInner>
    </Dialog.Outer>
  )
}
