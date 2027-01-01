import {View} from 'react-native'
import {type PathProps, type SvgProps} from 'react-native-svg'

import {Logomark} from '#/view/icons/Logomark'
import {Logotype} from '#/view/icons/Logotype'

export function LogomarkWithType({
  fill,
  width = 32,
  style,
}: {fill?: PathProps['fill']} & SvgProps) {
  const size = typeof width === 'number' ? width : Number.parseInt(String(width), 10) || 32
  const markSize = Math.round(size * 0.25)
  return (
    <View style={[{width: size, flexDirection: 'row', alignItems: 'center', gap: 6}, style as never]}>
      <Logomark width={markSize} />
      <Logotype width={size - markSize - 6} fill={fill} />
    </View>
  )
}
