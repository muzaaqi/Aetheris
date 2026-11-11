import QtQuick
import QtQuick.Layouts
import Caelestia.Config
import qs.components
import qs.services

StyledRect {
    id: root

    property bool isOpen: false
    property string currentPlatform: "antigravity"
    property string currentModel: currentPlatform === "claude" ? "Claude 3.7 Sonnet" : "Gemini 3.8 Flash"
    property string currentThinkingLevel: "High"
    property bool isSubmenuOpen: false

    signal modelSelected(string model, string thinking)
    signal dismissed()

    function toggle() {
        root.isOpen = !root.isOpen;
        if (!root.isOpen) {
            root.isSubmenuOpen = false;
        }
    }

    function close() {
        root.isOpen = false;
        root.isSubmenuOpen = false;
        root.dismissed();
    }

    readonly property var antigravityModels: [
        {
            id: "gemini-3.8-flash",
            label: "Gemini 3.8 Flash",
            thinking: true,
            badge: "",
            disabled: false
        },
        {
            id: "claude-sonnet-4.6",
            label: "Claude Sonnet 4.6 (Thinking)",
            thinking: false,
            badge: "Notice",
            disabled: false
        },
        {
            id: "claude-opus-4.6",
            label: "Claude Opus 4.6 (Thinking)",
            thinking: false,
            badge: "Notice",
            disabled: false
        },
        {
            id: "gpt-oss-120b",
            label: "GPT-OSS 120B (Medium)",
            thinking: false,
            badge: "Notice",
            disabled: false
        },
        {
            id: "gemini-4-carbon",
            label: "Gemini 4 Carbon",
            thinking: false,
            badge: "Unavailable",
            disabled: true
        },
        {
            id: "gemini-4-argon",
            label: "Gemini 4 Argon",
            thinking: false,
            badge: "Unavailable",
            disabled: true
        }
    ]

    readonly property var claudeModels: [
        {
            id: "claude-3-7-sonnet",
            label: "Claude 3.7 Sonnet (Thinking)",
            thinking: false,
            badge: "",
            disabled: false
        },
        {
            id: "claude-3-5-sonnet",
            label: "Claude 3.5 Sonnet",
            thinking: false,
            badge: "",
            disabled: false
        },
        {
            id: "claude-3-5-haiku",
            label: "Claude 3.5 Haiku",
            thinking: false,
            badge: "",
            disabled: false
        },
        {
            id: "claude-3-opus",
            label: "Claude 3 Opus",
            thinking: false,
            badge: "",
            disabled: false
        }
    ]

    readonly property var activeModelList: currentPlatform === "claude" ? claudeModels : antigravityModels

    visible: root.isOpen
    implicitWidth: 270
    implicitHeight: mainCol.implicitHeight + Tokens.padding.small * 2
    radius: Tokens.rounding.large
    color: Colours.palette.m3surfaceContainerHigh
    border.color: Colours.palette.m3outlineVariant
    border.width: 1
    z: 100

    ColumnLayout {
        id: mainCol

        spacing: Tokens.spacing.extraSmall
        anchors {
            left: parent.left
            right: parent.right
            top: parent.top
            margins: Tokens.padding.small
        }

        // Header Title
        StyledText {
            text: "Model"
            font: Tokens.font.label.small
            color: Colours.palette.m3onSurfaceVariant
            Layout.leftMargin: Tokens.padding.small
            Layout.topMargin: Tokens.padding.extraSmall
            Layout.bottomMargin: Tokens.padding.extraSmall
        }

        // Model List Repeater
        Repeater {
            id: modelRepeater

            model: root.activeModelList

            delegate: StyledRect {
                id: itemRect

                required property var modelData
                readonly property bool isSelected: root.currentModel === modelData.label || root.currentModel.startsWith(modelData.label)

                implicitHeight: 36
                radius: Tokens.rounding.medium
                color: modelData.disabled ? "transparent"
                     : (itemState.containsMouse || (modelData.thinking && root.isSubmenuOpen))
                       ? Colours.palette.m3surfaceContainerHighest
                       : isSelected ? Colours.palette.m3primaryContainer : "transparent"
                opacity: modelData.disabled ? 0.45 : 1.0
                Layout.fillWidth: true

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: Tokens.padding.small
                    anchors.rightMargin: Tokens.padding.small
                    spacing: Tokens.spacing.small

                    StyledText {
                        text: itemRect.modelData.label
                        font: Tokens.font.body.medium
                        color: itemRect.modelData.disabled ? Colours.palette.m3outline
                             : itemRect.isSelected ? Colours.palette.m3onPrimaryContainer
                             : Colours.palette.m3onSurface
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }

                    // Thinking level badge (e.g. High >)
                    RowLayout {
                        visible: itemRect.modelData.thinking
                        spacing: 2

                        StyledText {
                            text: root.currentThinkingLevel
                            font: Tokens.font.label.small
                            color: Colours.palette.m3onSurfaceVariant
                        }

                        MaterialIcon {
                            text: "chevron_right"
                            color: Colours.palette.m3onSurfaceVariant
                            fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                        }
                    }

                    // Status Badge (Notice, Unavailable)
                    StyledRect {
                        visible: itemRect.modelData.badge.length > 0
                        implicitHeight: 20
                        implicitWidth: badgeRow.implicitWidth + 8
                        radius: Tokens.rounding.small
                        color: Colours.palette.m3surfaceContainerLowest
                        border.color: Colours.palette.m3outlineVariant
                        border.width: 1

                        RowLayout {
                            id: badgeRow

                            anchors.centerIn: parent
                            spacing: 2

                            StyledText {
                                text: itemRect.modelData.badge
                                font: Tokens.font.label.small
                                color: Colours.palette.m3onSurfaceVariant
                            }

                            MaterialIcon {
                                text: "info"
                                color: Colours.palette.m3onSurfaceVariant
                                fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                            }
                        }
                    }

                    // Selection Checkmark for non-thinking models
                    MaterialIcon {
                        visible: !itemRect.modelData.thinking && itemRect.isSelected
                        text: "check"
                        color: itemRect.isSelected ? Colours.palette.m3onPrimaryContainer : Colours.palette.m3onSurface
                        fontStyle: Tokens.font.icon.builders.small.weight(Font.Bold).build()
                    }
                }

                StateLayer {
                    id: itemState

                    anchors.fill: parent
                    radius: Tokens.rounding.medium
                    cursorShape: itemRect.modelData.disabled ? Qt.ArrowCursor : Qt.PointingHandCursor
                    onClicked: {
                        if (itemRect.modelData.disabled)
                            return;

                        if (itemRect.modelData.thinking) {
                            root.isSubmenuOpen = !root.isSubmenuOpen;
                        } else {
                            root.isSubmenuOpen = false;
                            root.currentModel = itemRect.modelData.label;
                            root.modelSelected(itemRect.modelData.label, "");
                            root.close();
                        }
                    }
                }
            }
        }

        // Divider
        StyledRect {
            implicitHeight: 1
            Layout.fillWidth: true
            Layout.topMargin: Tokens.spacing.extraSmall
            Layout.bottomMargin: Tokens.spacing.extraSmall
            color: Colours.palette.m3outlineVariant
        }

        // View Usage Option
        StyledRect {
            id: usageRect

            implicitHeight: 34
            radius: Tokens.rounding.medium
            color: usageState.containsMouse ? Colours.palette.m3surfaceContainerHighest : "transparent"
            Layout.fillWidth: true

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: Tokens.padding.small
                anchors.rightMargin: Tokens.padding.small
                spacing: Tokens.spacing.small

                MaterialIcon {
                    text: "insights"
                    color: Colours.palette.m3onSurfaceVariant
                    fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                }

                StyledText {
                    text: "View Usage"
                    font: Tokens.font.label.medium
                    color: Colours.palette.m3onSurface
                    Layout.fillWidth: true
                }

                MaterialIcon {
                    text: "chevron_right"
                    color: Colours.palette.m3outline
                    fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                }
            }

            StateLayer {
                id: usageState

                anchors.fill: parent
                radius: Tokens.rounding.medium
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    root.close();
                }
            }
        }
    }

    // Thinking Level Submenu Popup
    StyledRect {
        id: thinkingSubmenu

        visible: root.isOpen && root.isSubmenuOpen && root.currentPlatform === "antigravity"
        anchors.left: root.right
        anchors.leftMargin: Tokens.spacing.extraSmall
        anchors.top: root.top
        anchors.topMargin: 36
        implicitWidth: 120
        implicitHeight: submenuCol.implicitHeight + Tokens.padding.small * 2
        radius: Tokens.rounding.large
        color: Colours.palette.m3surfaceContainerHigh
        border.color: Colours.palette.m3outlineVariant
        border.width: 1
        z: 110

        ColumnLayout {
            id: submenuCol

            spacing: Tokens.spacing.extraSmall
            anchors.fill: parent
            anchors.margins: Tokens.padding.small

            Repeater {
                model: ["Low", "Medium", "High"]

                delegate: StyledRect {
                    id: subItemRect

                    required property string modelData
                    readonly property bool isSelected: root.currentThinkingLevel === modelData

                    implicitHeight: 32
                    radius: Tokens.rounding.medium
                    color: subState.containsMouse ? Colours.palette.m3surfaceContainerHighest : "transparent"
                    Layout.fillWidth: true

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: Tokens.padding.small
                        anchors.rightMargin: Tokens.padding.small

                        StyledText {
                            text: subItemRect.modelData
                            font: Tokens.font.label.medium
                            color: Colours.palette.m3onSurface
                            Layout.fillWidth: true
                        }

                        MaterialIcon {
                            visible: subItemRect.isSelected
                            text: "check"
                            color: Colours.palette.m3onSurface
                            fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                        }
                    }

                    StateLayer {
                        id: subState

                        anchors.fill: parent
                        radius: Tokens.rounding.medium
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            root.currentThinkingLevel = subItemRect.modelData;
                            root.currentModel = "Gemini 3.8 Flash";
                            root.modelSelected("Gemini 3.8 Flash", subItemRect.modelData);
                            root.close();
                        }
                    }
                }
            }
        }
    }
}
