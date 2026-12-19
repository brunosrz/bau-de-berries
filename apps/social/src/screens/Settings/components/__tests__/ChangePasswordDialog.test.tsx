import {act, fireEvent, render, screen, waitFor} from '@testing-library/react-native'

import {ChangePasswordDialog} from '../ChangePasswordDialog'

const mockRequest = jest.fn()
const mockLogout = jest.fn()
jest.mock('#/lib/baudeberries', () => ({socialRequest: (...args: unknown[]) => mockRequest(...args)}))
jest.mock('#/state/session', () => ({useSessionApi: () => ({logoutCurrentAccount: mockLogout})}))
jest.mock('@lingui/react', () => ({
  useLingui: () => ({_: (message: {message: string}) => message.message, t: (strings: TemplateStringsArray) => strings[0]}),
  Trans: ({children}: {children: React.ReactNode}) => children,
}))
jest.mock('#/alf', () => ({
  atoms: new Proxy({}, {get: () => ({})}),
  android: () => ({}),
  web: () => ({}),
}))
jest.mock('#/components/Typography', () => {
  const {Text} = require('react-native') as typeof import('react-native')
  return {Text}
})
jest.mock('#/components/forms/TextField', () => ({LabelText: ({children}: {children: React.ReactNode}) => <>{children}</>}))
jest.mock('#/view/com/util/error/ErrorMessage', () => ({ErrorMessage: () => null}))
jest.mock('#/components/Dialog', () => ({
  Outer: ({children, preventDismiss}: {children: React.ReactNode; preventDismiss: boolean}) => {
    const {View} = require('react-native') as typeof import('react-native')
    return <View testID="dialog" accessibilityState={{busy: preventDismiss}}>{children}</View>
  },
  Handle: () => null,
  ScrollableInner: ({children}: {children: React.ReactNode}) => <>{children}</>,
}))
jest.mock('#/components/Button', () => {
  const {Pressable, Text} = require('react-native') as typeof import('react-native')
  return {
    Button: ({label, onPress, disabled}: {label: string; onPress: () => void; disabled: boolean}) =>
      <Pressable accessibilityLabel={label} onPress={onPress} disabled={disabled} />,
    ButtonText: Text,
  }
})
jest.mock('#/components/forms/PasswordField', () => {
  const {TextInput} = require('react-native') as typeof import('react-native')
  return {PasswordField: (props: React.ComponentProps<typeof TextInput> & {label: string}) =>
    <TextInput {...props} accessibilityLabel={props.label} />}
})
jest.mock('#/components/Toast', () => ({show: jest.fn()}))

it('envia a senha com CSRF e encerra a sessão após sucesso', async () => {
  mockRequest.mockResolvedValueOnce({accountSession: {account: {id: 'a'}, csrfToken: 'token'}})
    .mockResolvedValueOnce({})
  const close = jest.fn((callback: () => void) => callback())
  render(<ChangePasswordDialog control={{close} as never} />)
  fireEvent.changeText(screen.getByLabelText('Current password'), 'old-password')
  fireEvent.changeText(screen.getByLabelText('New password'), 'new-password-123')
  await act(async () => { fireEvent.press(screen.getByLabelText('Change password')) })
  await waitFor(() => expect(mockLogout).toHaveBeenCalled())
  expect(mockRequest).toHaveBeenLastCalledWith('SocialGraph', {
    method: 'account.changePassword',
    input: {currentPassword: 'old-password', password: 'new-password-123'},
  }, 'token')
})

it('rejeita senha curta sem consultar a API', () => {
  jest.clearAllMocks()
  render(<ChangePasswordDialog control={{close: jest.fn()} as never} />)
  fireEvent.press(screen.getByLabelText('Change password'))
  expect(mockRequest).not.toHaveBeenCalled()
})
