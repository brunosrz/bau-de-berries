const { withProjectBuildGradle } = require('expo/config-plugins');

module.exports = function withBitdriftMaven(config) {
  return withProjectBuildGradle(config, (result) => {
    if (result.modResults.language !== 'groovy') {
      throw new Error(
        'O projeto Android precisa usar Groovy para configurar o Maven',
      );
    }
    const marker = '// Baú: repositório Maven do Bitdrift';
    if (!result.modResults.contents.includes(marker)) {
      result.modResults.contents += `\n${marker}
allprojects {
  repositories {
    maven {
      url 'https://dl.bitdrift.io/sdk/android-maven'
      content { includeGroup 'io.bitdrift' }
    }
  }
}
`;
    }
    return result;
  });
};
