const { getDefaultConfig } = require('expo/metro-config')
const { withBloodNative } = require('blood-native/metro')

module.exports = withBloodNative(getDefaultConfig(__dirname))
