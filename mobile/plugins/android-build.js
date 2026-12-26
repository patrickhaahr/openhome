const { withAppBuildGradle, withGradleProperties } = require('expo/config-plugins')

const BUNDLE_AGAIN_WHEN_BLOOD_CHANGES = `
tasks.matching { it.name.startsWith('createBundle') }.configureEach { inputs.dir(new File(rootDir, '../.app')) }
`

const withEnoughMemory = (config) =>
  withGradleProperties(config, (next) => {
    next.modResults.find(({ key }) => key === 'org.gradle.jvmargs').value = '-Xmx4g -XX:MaxMetaspaceSize=1g'
    return next
  })

const withFreshBundle = (config) =>
  withAppBuildGradle(config, (next) => {
    if (!next.modResults.contents.includes(BUNDLE_AGAIN_WHEN_BLOOD_CHANGES)) next.modResults.contents += BUNDLE_AGAIN_WHEN_BLOOD_CHANGES
    return next
  })

module.exports = (config) => withFreshBundle(withEnoughMemory(config))
