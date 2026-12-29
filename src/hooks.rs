//! Functions of the game the runtime wants to watch or change (offsets into the image, 2.2091). Shared by converter and runtime.
pub const HOOKS: &[(u32, &str)] = &[
    (0x3066e0, "MenuLayer::init"), (0x3ae538, "CCScheduler::update"), (0x10663c, "GJBaseGameLayer::update"), (0x107f44, "GJBaseGameLayer::processCommands"),
    (0x108208, "GJBaseGameLayer::checkRepellPlayer"), (0x7d960, "PlayLayer::destroyPlayer"), (0x81d7c, "PlayLayer::resetLevel"), (0x3658dc, "PlayerObject::create"), (0x77624, "PlayLayer::levelComplete"), (0x82e88, "PlayLayer::pauseGame"), (0x421c7c, "PlatformToolbox::toggleFullScreen"),
    (0x425fb4, "UILayer::togglePlatformerMode"), (0x427fcc, "UILayer::ccTouchBegan"), (0x76f2c, "PlayLayer::onQuit"), (0x221c5c, "CCScene::create"), (0x29fad4, "CCTime::gettimeofdayCocos2d"), (0x3e2bb0, "CCDirector::setupScreenScale"), (0x3e2e50, "CCDirector::updateContentScale"), (0x427dd0, "UILayer::toggleMenuVisibility"), (0x2ef2c0, "GameManager::getGameVariable"), (0x3e99c4, "CCImage::initWithString"),
];
