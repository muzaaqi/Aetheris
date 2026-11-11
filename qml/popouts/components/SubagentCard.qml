import QtQuick
import QtQuick.Layouts
import Caelestia.Config
import qs.components
import qs.services

StyledRect {
    id: root

    property string role: ""
    property string status: "completed"
    property string summary: ""
    property bool expanded: false

    readonly property bool isRunning: root.status.toLowerCase() === "running"
    readonly property bool isFailed: root.status.toLowerCase() === "failed" || root.status.toLowerCase() === "error"
    readonly property bool hasSummary: Boolean(root.summary && root.summary.trim().length > 0)

    implicitWidth: 420
    implicitHeight: mainCol.implicitHeight + Tokens.padding.medium * 2
    radius: Tokens.rounding.large
    color: Colours.palette.m3surfaceContainerHigh
    border.color: isRunning ? Colours.palette.m3tertiary : Colours.palette.m3outlineVariant
    border.width: isRunning ? 2 : 1

    ColumnLayout {
        id: mainCol

        anchors {
            left: parent.left
            right: parent.right
            top: parent.top
            margins: Tokens.padding.medium
        }
        spacing: Tokens.spacing.small

        // Header Row (Clickable to toggle expand if hasSummary)
        Item {
            id: headerArea

            Layout.fillWidth: true
            implicitHeight: Math.max(headerRow.implicitHeight, 28)

            RowLayout {
                id: headerRow

                anchors.fill: parent
                spacing: Tokens.spacing.small

                MaterialIcon {
                    text: "smart_toy"
                    color: root.isRunning ? Colours.palette.m3tertiary : Colours.palette.m3primary
                    fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                }

                StyledText {
                    text: root.role ? root.role : "Autonomous Subagent"
                    font: Tokens.font.title.small
                    color: Colours.palette.m3onSurface
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }

                // Status Badge
                StyledRect {
                    implicitHeight: 24
                    implicitWidth: statusRow.implicitWidth + Tokens.padding.small * 2
                    radius: Tokens.rounding.full
                    color: root.isRunning ? Colours.palette.m3tertiaryContainer
                         : root.isFailed ? Colours.palette.m3errorContainer
                         : Colours.palette.m3primaryContainer

                    RowLayout {
                        id: statusRow

                        anchors.centerIn: parent
                        spacing: Tokens.spacing.extraSmall

                        MaterialIcon {
                            text: root.isRunning ? "hourglass_top"
                                : root.isFailed ? "cancel"
                                : "check_circle"
                            color: root.isRunning ? Colours.palette.m3onTertiaryContainer
                                 : root.isFailed ? Colours.palette.m3onErrorContainer
                                 : Colours.palette.m3onPrimaryContainer
                            fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                        }

                        StyledText {
                            text: root.isRunning ? "Running"
                                : root.isFailed ? "Failed"
                                : "Done"
                            color: root.isRunning ? Colours.palette.m3onTertiaryContainer
                                 : root.isFailed ? Colours.palette.m3onErrorContainer
                                 : Colours.palette.m3onPrimaryContainer
                            font: Tokens.font.label.small
                        }
                    }
                }

                // Expand/Collapse Chevron (visible if hasSummary)
                MaterialIcon {
                    visible: root.hasSummary
                    text: root.expanded ? "expand_less" : "expand_more"
                    color: Colours.palette.m3onSurfaceVariant
                    fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                }
            }

            StateLayer {
                visible: root.hasSummary
                anchors.fill: parent
                radius: Tokens.rounding.small
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    root.expanded = !root.expanded;
                }
            }
        }

        // Expandable Body: Displays the subagent's summary or return message
        StyledRect {
            id: summaryBox

            visible: root.expanded && root.hasSummary
            Layout.fillWidth: true
            implicitHeight: summaryText.implicitHeight + Tokens.padding.medium * 2
            radius: Tokens.rounding.small
            color: Colours.palette.m3surfaceContainerLowest
            clip: true

            StyledText {
                id: summaryText

                width: parent.width - Tokens.padding.medium * 2
                x: Tokens.padding.medium
                y: Tokens.padding.medium
                text: root.summary
                textFormat: Text.MarkdownText
                font: Tokens.font.body.small
                color: Colours.palette.m3onSurface
                wrapMode: Text.Wrap
            }
        }
    }
}
