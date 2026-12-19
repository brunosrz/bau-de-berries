import {forwardRef} from 'react'
import {Image} from 'expo-image'
import {type SvgProps} from 'react-native-svg'

type Props = SvgProps & {allowVariants?: boolean}

export const Logo = forwardRef(function Logo(
  {width = 32, style}: Props,
  _ref,
) {
  const size = typeof width === 'number' ? width : Number.parseInt(String(width), 10) || 32
  return (
    <Image
      source={require('../../../public/favicon-512x512.png')}
      accessibilityLabel="Baú de Berries"
      contentFit="contain"
      style={[{width: size, height: size}, style as never]}
    />
  )
})
