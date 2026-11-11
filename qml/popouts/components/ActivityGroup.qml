import QtQuick
import QtQuick.Layouts
import Caelestia.Config
import qs.components
import qs.services

Item {
    id: root

    property string headerText: "Activity"
    property string status: "completed"
    property var activitySteps: []
    property bool userToggled: false
    property bool isExpanded: status === "running"

    onStatusChanged: {
        if (!root.userToggled) {
            root.isExpanded = (root.status === "running");
        }
    }

    readonly property string dynamicRunningTitle: {
        if (parsedSteps.length === 0)
            return "Working...";
        var last = parsedSteps[parsedSteps.length - 1];
        if (!last)
            return "Working...";
        var target = last.target || "";
        switch (last.action) {
            case "ran":
                return "Running " + (target.length > 0 ? target : "command");
            case "edited":
                return "Editing " + (target.length > 0 ? target : "file");
            case "created":
                return "Creating " + (target.length > 0 ? target : "file");
            case "analyzed":
                return "Reading " + (target.length > 0 ? target : "file");
            case "dispatched":
                return "Running " + (target.length > 0 ? target : "subagent");
            case "killed":
                return "Killed task " + target;
            case "canceled":
                return "Canceled " + target;
            default:
                return (last.verb || "Working") + (target.length > 0 ? (" " + target) : "");
        }
    }

    readonly property string displayTitle: {
        if (root.status === "running") {
            return root.dynamicRunningTitle;
        }
        if (root.headerText && root.headerText.length > 0 && root.headerText !== "Activity") {
            return root.headerText;
        }
        return "Worked";
    }

    readonly property var parsedSteps: {
        if (!root.activitySteps)
            return [];
        if (Array.isArray(root.activitySteps))
            return root.activitySteps;
        try {
            return JSON.parse(root.activitySteps);
        } catch (e) {
            return [];
        }
    }

    implicitWidth: parent ? parent.width : 300
    implicitHeight: mainLayout.implicitHeight

    function getIconSymbol(icon) {
        switch (icon) {
            case "rust": return "🦀";
            case "terminal": return ">_";
            case "python": return "🐍";
            case "subagent": return "🤖";
            case "qml":
            case "file":
            default: return "📄";
        }
    }

    ColumnLayout {
        id: mainLayout

        spacing: Tokens.spacing.extraSmall
        anchors {
            left: parent.left
            right: parent.right
        }

        // Group Header
        Item {
            id: headerRow

            Layout.fillWidth: true
            implicitHeight: 26

            Rectangle {
                id: headerHover

                anchors.fill: parent
                radius: Tokens.rounding.small
                color: headerMouse.containsMouse ? Colours.palette.m3surfaceContainerHigh : "transparent"
            }

            RowLayout {
                anchors {
                    left: parent.left
                    leftMargin: Tokens.padding.extraSmall
                    right: parent.right
                    rightMargin: Tokens.padding.extraSmall
                    verticalCenter: parent.verticalCenter
                }
                spacing: Tokens.spacing.small

                StyledText {
                    text: root.displayTitle
                    font: Tokens.font.body.small
                    color: Colours.palette.m3onSurfaceVariant
                    Layout.fillWidth: true
                    elide: Text.ElideRight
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
                    root.userToggled = true;
                    root.isExpanded = !root.isExpanded;
                }
            }
        }

        // Steps List
        ColumnLayout {
            id: stepsColumn

            visible: root.isExpanded && root.parsedSteps.length > 0
            Layout.fillWidth: true
            spacing: 2

            Repeater {
                model: root.parsedSteps

                delegate: Item {
                    id: stepDelegate

                    required property var modelData

                    Layout.fillWidth: true
                    implicitHeight: 26

                    Rectangle {
                        id: rowHover

                        anchors.fill: parent
                        radius: Tokens.rounding.small
                        color: rowMouse.containsMouse ? Colours.palette.m3surfaceContainerHigh : "transparent"
                    }

                    RowLayout {
                        anchors {
                            left: parent.left
                            leftMargin: Tokens.padding.small
                            right: parent.right
                            rightMargin: Tokens.padding.small
                            verticalCenter: parent.verticalCenter
                        }
                        spacing: Tokens.spacing.small

                        // Verb (e.g. "Analyzed", "Ran", "Edited")
                        StyledText {
                            text: stepDelegate.modelData.verb || "Ran"
                            font: Tokens.font.body.small
                            color: Colours.palette.m3outline
                        }

                        // Icon (e.g. 🦀, 📄, >_, 🤖)
                        StyledText {
                            text: root.getIconSymbol(stepDelegate.modelData.icon)
                            font: stepDelegate.modelData.icon === "terminal" ? Tokens.font.label.small : Tokens.font.body.small
                            color: stepDelegate.modelData.icon === "terminal" ? Colours.palette.m3primary : Colours.palette.m3onSurface
                        }

                        // Target (file name, command summary)
                        StyledText {
                            text: stepDelegate.modelData.target || ""
                            font: Tokens.font.body.small
                            color: Colours.palette.m3onSurface
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                        }

                        // Line info or detail (#L1-50, etc.)
                        StyledText {
                            visible: typeof stepDelegate.modelData.detail === "string" && stepDelegate.modelData.detail.length > 0 && stepDelegate.modelData.detail !== ">"
                            text: stepDelegate.modelData.detail || ""
                            font: Tokens.font.body.small
                            color: Colours.palette.m3outline
                        }

                        // Added lines diff (+N)
                        StyledText {
                            visible: typeof stepDelegate.modelData.diff_add === "number" && stepDelegate.modelData.diff_add > 0
                            text: "+" + (stepDelegate.modelData.diff_add || 0)
                            font: Tokens.font.body.small
                            color: "#4ade80"
                        }

                        // Deleted lines diff (-M)
                        StyledText {
                            visible: typeof stepDelegate.modelData.diff_del === "number" && stepDelegate.modelData.diff_del >= 0
                            text: "-" + (stepDelegate.modelData.diff_del || 0)
                            font: Tokens.font.body.small
                            color: "#f87171"
                        }

                        // Right chevron for commands or detail items
                        StyledText {
                            visible: (stepDelegate.modelData.action === "ran" && (!stepDelegate.modelData.detail || !stepDelegate.modelData.detail.endsWith(">"))) || stepDelegate.modelData.detail === ">"
                            text: ">"
                            font: Tokens.font.body.small
                            color: Colours.palette.m3outline
                        }
                    }

                    MouseArea {
                        id: rowMouse

                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                    }
                }
            }
        }

        // Status indicator if actively working
        Item {
            id: workingRow

            visible: root.status === "running" && root.isExpanded
            Layout.fillWidth: true
            implicitHeight: 22

            RowLayout {
                anchors {
                    left: parent.left
                    leftMargin: Tokens.padding.small
                    verticalCenter: parent.verticalCenter
                }
                spacing: Tokens.spacing.small

                StyledText {
                    text: "Working"
                    font: Tokens.font.body.small
                    color: Colours.palette.m3outline
                }
            }
        }
    }
}
