import QtQuick
import QtQuick.Layouts
import Caelestia.Config
import qs.components
import qs.services

StyledRect {
    id: root

    property int fileCount: 0
    property int diffAdd: 0
    property int diffDel: 0

    signal reviewClicked()

    implicitWidth: parent ? parent.width : 280
    implicitHeight: 36
    radius: Tokens.rounding.medium
    color: Colours.palette.m3surfaceContainer
    border.color: Colours.palette.m3outlineVariant
    border.width: 1

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: Tokens.padding.small
        anchors.rightMargin: Tokens.padding.small
        spacing: Tokens.spacing.small

        // Left section: Files count and diff counters
        RowLayout {
            spacing: Tokens.spacing.extraSmall
            Layout.alignment: Qt.AlignVCenter

            StyledText {
                text: root.fileCount + (root.fileCount === 1 ? " file changed" : " files changed")
                font: Tokens.font.label.medium
                color: Colours.palette.m3onSurface
            }

            StyledText {
                text: "+" + root.diffAdd
                font: Tokens.font.label.small
                color: Colours.palette.m3tertiary
            }

            StyledText {
                text: "-" + root.diffDel
                font: Tokens.font.label.small
                color: Colours.palette.m3error
            }

            MaterialIcon {
                text: "chevron_right"
                color: Colours.palette.m3onSurfaceVariant
                fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
            }
        }

        Item {
            Layout.fillWidth: true
        }

        // Right section: Review button
        StyledRect {
            id: reviewButton

            implicitHeight: 26
            implicitWidth: reviewContent.implicitWidth + Tokens.padding.small * 2
            radius: Tokens.rounding.small
            color: reviewState.containsMouse ? Colours.palette.m3secondaryContainer : Colours.palette.m3surfaceContainerHigh
            border.color: Colours.palette.m3outlineVariant
            border.width: 1
            Layout.alignment: Qt.AlignVCenter

            RowLayout {
                id: reviewContent

                anchors.centerIn: parent
                spacing: Tokens.spacing.extraSmall

                MaterialIcon {
                    text: "difference"
                    color: Colours.palette.m3onSurface
                    fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                }

                StyledText {
                    text: "Review"
                    font: Tokens.font.label.small
                    color: Colours.palette.m3onSurface
                }
            }

            StateLayer {
                id: reviewState

                anchors.fill: parent
                radius: Tokens.rounding.small
                cursorShape: Qt.PointingHandCursor
                onClicked: root.reviewClicked()
            }
        }
    }
}
