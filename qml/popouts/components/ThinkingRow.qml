import QtQuick
import QtQuick.Layouts
import Caelestia.Config
import qs.components
import qs.services

Item {
    id: root

    property string thinkingText: ""
    property bool isExpanded: false

    implicitWidth: parent ? parent.width : 300
    implicitHeight: mainLayout.implicitHeight

    ColumnLayout {
        id: mainLayout

        spacing: Tokens.spacing.extraSmall
        anchors {
            left: parent.left
            right: parent.right
        }

        Item {
            id: headerRow

            Layout.fillWidth: true
            implicitHeight: 24

            Rectangle {
                id: hoverBg

                anchors.fill: parent
                radius: Tokens.rounding.small
                color: headerMouse.containsMouse ? Colours.palette.m3surfaceContainerHigh : "transparent"
            }

            RowLayout {
                anchors {
                    left: parent.left
                    leftMargin: Tokens.padding.extraSmall
                    verticalCenter: parent.verticalCenter
                }
                spacing: Tokens.spacing.extraSmall

                StyledText {
                    text: "Thinking"
                    font: Tokens.font.body.small
                    color: Colours.palette.m3outline
                }

                StyledText {
                    text: root.isExpanded ? "v" : ">"
                    font: Tokens.font.body.small
                    color: Colours.palette.m3outline
                }
            }

            MouseArea {
                id: headerMouse

                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    root.isExpanded = !root.isExpanded;
                }
            }
        }

        StyledRect {
            id: thinkingContent

            visible: root.isExpanded && root.thinkingText.length > 0
            Layout.fillWidth: true
            implicitHeight: thinkingTextItem.implicitHeight + Tokens.padding.medium * 2
            radius: Tokens.rounding.small
            color: Colours.palette.m3surfaceContainerLow

            StyledText {
                id: thinkingTextItem

                anchors {
                    fill: parent
                    margins: Tokens.padding.medium
                }
                text: root.thinkingText
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font: Tokens.font.body.small
                color: Colours.palette.m3onSurfaceVariant
            }
        }
    }
}
