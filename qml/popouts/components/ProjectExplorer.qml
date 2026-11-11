import QtQuick
import QtQuick.Layouts
import Caelestia.Config
import qs.components
import qs.services

Item {
    id: root

    property var projects: []
    property string activeSessionId: ""
    property string currentPlatform: "antigravity"
    property bool isFilterActive: false
    property string filterText: ""
    property var collapsedProjects: ({})

    readonly property var filteredProjects: {
        if (!root.projects || root.projects.length === 0)
            return [];
        if (!root.filterText.trim())
            return root.projects;

        const q = root.filterText.trim().toLowerCase();
        const results = [];
        for (let i = 0; i < root.projects.length; i++) {
            const p = root.projects[i];
            const nameMatch = p.name.toLowerCase().includes(q);
            const matchingSessions = (p.sessions || []).filter(function(s) {
                return s.title.toLowerCase().includes(q);
            });
            if (nameMatch || matchingSessions.length > 0) {
                results.push({
                    id: p.id,
                    name: p.name,
                    path: p.path,
                    sessions: nameMatch ? p.sessions : matchingSessions
                });
            }
        }
        return results;
    }

    signal sessionSelected(string platform, string projectId, string sessionId)
    signal platformChanged(string platform)
    signal newSessionRequested()
    signal filterToggled()

    function isProjectExpanded(projectId) {
        return !Boolean(root.collapsedProjects[projectId]);
    }

    function toggleProject(projectId) {
        const copy = Object.assign({}, root.collapsedProjects);
        if (copy[projectId]) {
            delete copy[projectId];
        } else {
            copy[projectId] = true;
        }
        root.collapsedProjects = copy;
    }

    function platformLabel(plat) {
        if (plat === "claude") return "Claude Code";
        if (plat === "direct") return "Direct LLM";
        return "Antigravity";
    }

    function platformIcon(plat) {
        if (plat === "claude") return "terminal";
        if (plat === "direct") return "api";
        return "smart_toy";
    }

    // Flush sidebar background
    StyledRect {
        anchors.fill: parent
        color: Colours.palette.m3surfaceContainerLow
    }

    ColumnLayout {
        spacing: Tokens.spacing.small
        anchors {
            fill: parent
            margins: Tokens.padding.medium
        }

        // Platform Selector Dropdown Button
        StyledRect {
            id: platformBtn

            implicitHeight: 34
            radius: Tokens.rounding.medium
            color: platformPopup.isOpen ? Colours.palette.m3surfaceContainerHighest : Colours.palette.m3surfaceContainer
            border.color: Colours.palette.m3outlineVariant
            border.width: 1
            Layout.fillWidth: true

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: Tokens.padding.small
                anchors.rightMargin: Tokens.padding.small
                spacing: Tokens.spacing.small

                MaterialIcon {
                    text: root.platformIcon(root.currentPlatform)
                    color: Colours.palette.m3primary
                    fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                }

                StyledText {
                    text: root.platformLabel(root.currentPlatform)
                    font: Tokens.font.label.large
                    color: Colours.palette.m3onSurface
                    Layout.fillWidth: true
                }

                MaterialIcon {
                    text: platformPopup.isOpen ? "arrow_drop_up" : "arrow_drop_down"
                    color: Colours.palette.m3onSurfaceVariant
                    fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                }
            }

            StateLayer {
                anchors.fill: parent
                radius: Tokens.rounding.medium
                cursorShape: Qt.PointingHandCursor
                onClicked: platformPopup.isOpen = !platformPopup.isOpen
            }
        }

        // Header Row: "Projects" + Actions
        RowLayout {
            spacing: Tokens.spacing.small
            Layout.fillWidth: true

            StyledText {
                text: "Projects"
                font: Tokens.font.title.small
                color: Colours.palette.m3onSurface
                Layout.fillWidth: true
            }

            // Filter button
            StyledRect {
                implicitWidth: 28
                implicitHeight: 28
                radius: Tokens.rounding.full
                color: root.isFilterActive ? Colours.palette.m3surfaceContainerHighest : "transparent"
                Accessible.role: Accessible.Button
                Accessible.name: "Filter Projects"

                MaterialIcon {
                    text: "filter_list"
                    color: Colours.palette.m3onSurfaceVariant
                    fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                    anchors.centerIn: parent
                }

                StateLayer {
                    anchors.fill: parent
                    radius: Tokens.rounding.full
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        root.isFilterActive = !root.isFilterActive;
                        if (!root.isFilterActive) {
                            root.filterText = "";
                        }
                        root.filterToggled();
                    }
                }
            }

            // New Session button
            StyledRect {
                implicitWidth: 28
                implicitHeight: 28
                radius: Tokens.rounding.full
                color: "transparent"
                Accessible.role: Accessible.Button
                Accessible.name: "New Session"

                MaterialIcon {
                    text: "add"
                    color: Colours.palette.m3onSurfaceVariant
                    fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                    anchors.centerIn: parent
                }

                StateLayer {
                    anchors.fill: parent
                    radius: Tokens.rounding.full
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.newSessionRequested()
                }
            }
        }

        // Search Filter Input Box (conditional)
        StyledRect {
            visible: root.isFilterActive
            implicitHeight: 32
            radius: Tokens.rounding.medium
            color: Colours.palette.m3surfaceContainerHigh
            border.color: Colours.palette.m3outlineVariant
            border.width: 1
            Layout.fillWidth: true

            RowLayout {
                spacing: Tokens.spacing.extraSmall
                anchors {
                    fill: parent
                    leftMargin: Tokens.padding.small
                    rightMargin: Tokens.padding.small
                }

                MaterialIcon {
                    text: "search"
                    color: Colours.palette.m3onSurfaceVariant
                    fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                }

                TextInput {
                    id: filterInput

                    color: Colours.palette.m3onSurface
                    font: Tokens.font.body.small
                    clip: true
                    text: root.filterText
                    Layout.fillWidth: true

                    onTextChanged: {
                        root.filterText = text;
                    }

                    StyledText {
                        anchors.fill: parent
                        text: "Filter..."
                        font: parent.font
                        color: Colours.palette.m3onSurfaceVariant
                        visible: !filterInput.text
                    }
                }
            }
        }

        // Projects & Sessions List View
        ListView {
            id: projectListView

            clip: true
            spacing: Tokens.spacing.small
            boundsBehavior: Flickable.StopAtBounds
            model: root.filteredProjects
            Layout.fillWidth: true
            Layout.fillHeight: true

            delegate: ColumnLayout {
                id: projectDelegate

                required property var modelData
                readonly property bool isExpanded: root.isProjectExpanded(modelData.id)

                width: projectListView.width
                spacing: 2

                // Project Folder Header Row
                StyledRect {
                    implicitHeight: 32
                    radius: Tokens.rounding.medium
                    color: "transparent"
                    Layout.fillWidth: true

                    RowLayout {
                        spacing: Tokens.spacing.extraSmall
                        anchors {
                            fill: parent
                            leftMargin: Tokens.padding.extraSmall
                            rightMargin: Tokens.padding.extraSmall
                        }

                        MaterialIcon {
                            text: projectDelegate.isExpanded ? "keyboard_arrow_down" : "keyboard_arrow_right"
                            color: Colours.palette.m3outline
                            fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                        }

                        MaterialIcon {
                            text: "folder"
                            color: Colours.palette.m3onSurfaceVariant
                            fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                        }

                        StyledText {
                            text: projectDelegate.modelData.name
                            font: Tokens.font.label.medium
                            color: Colours.palette.m3onSurface
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                    }

                    StateLayer {
                        anchors.fill: parent
                        radius: Tokens.rounding.medium
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.toggleProject(projectDelegate.modelData.id)
                    }
                }

                // Sessions List under Project (loaded lazily when expanded)
                Loader {
                    id: sessionLoader

                    active: projectDelegate.isExpanded
                    visible: active
                    Layout.fillWidth: true
                    Layout.leftMargin: Tokens.padding.medium

                    sourceComponent: ColumnLayout {
                        spacing: 2

                        Repeater {
                            id: sessionRepeater

                            model: projectDelegate.modelData.sessions || []

                            delegate: StyledRect {
                                id: sessionItem

                                required property var modelData
                                readonly property bool isActive: root.activeSessionId === modelData.id

                                implicitHeight: 32
                                radius: Tokens.rounding.medium
                                color: isActive ? Colours.palette.m3surfaceContainerHighest : "transparent"
                                border.color: isActive ? Colours.palette.m3outlineVariant : "transparent"
                                border.width: isActive ? 1 : 0
                                Layout.fillWidth: true

                                RowLayout {
                                    spacing: Tokens.spacing.small
                                    anchors {
                                        fill: parent
                                        leftMargin: Tokens.padding.small
                                        rightMargin: Tokens.padding.small
                                    }

                                    StyledText {
                                        text: sessionItem.modelData.title || "Untitled Session"
                                        font: Tokens.font.body.small
                                        color: sessionItem.isActive ? Colours.palette.m3onSurface : Colours.palette.m3onSurfaceVariant
                                        elide: Text.ElideRight
                                        Layout.fillWidth: true
                                    }

                                    StyledText {
                                        text: sessionItem.modelData.time_ago || ""
                                        font: Tokens.font.label.small
                                        color: Colours.palette.m3outline
                                    }
                                }

                                StateLayer {
                                    anchors.fill: parent
                                    radius: Tokens.rounding.medium
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        root.sessionSelected(root.currentPlatform, projectDelegate.modelData.id, sessionItem.modelData.id);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Empty State Placeholder
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            visible: root.filteredProjects.length === 0

            ColumnLayout {
                anchors.centerIn: parent
                spacing: Tokens.spacing.small

                MaterialIcon {
                    Layout.alignment: Qt.AlignHCenter
                    text: "folder_open"
                    color: Colours.palette.m3outline
                    fontStyle: Tokens.font.icon.builders.large.weight(Font.Normal).build()
                }

                StyledText {
                    Layout.alignment: Qt.AlignHCenter
                    text: root.filterText ? "No matching projects" : "No projects found"
                    font: Tokens.font.body.small
                    color: Colours.palette.m3outline
                }
            }
        }
    }

    // Platform Dropdown Menu Popup (floating overlay)
    StyledRect {
        id: platformPopup

        property bool isOpen: false

        visible: isOpen
        radius: Tokens.rounding.medium
        color: Colours.palette.m3surfaceContainerHigh
        border.color: Colours.palette.m3outlineVariant
        border.width: 1
        z: 100

        anchors {
            left: parent.left
            right: parent.right
            top: parent.top
            leftMargin: Tokens.padding.medium
            rightMargin: Tokens.padding.medium
            topMargin: Tokens.padding.medium + 38
        }
        implicitHeight: platCol.implicitHeight + Tokens.padding.extraSmall * 2

        ColumnLayout {
            id: platCol

            spacing: 2
            anchors.fill: parent
            anchors.margins: Tokens.padding.extraSmall

            Repeater {
                model: [
                    { id: "antigravity", label: "Antigravity", icon: "smart_toy" },
                    { id: "claude", label: "Claude Code", icon: "terminal" },
                    { id: "direct", label: "Direct LLM", icon: "api" }
                ]

                delegate: StyledRect {
                    id: platChoice

                    required property var modelData
                    readonly property bool isSelected: root.currentPlatform === modelData.id

                    implicitHeight: 34
                    radius: Tokens.rounding.small
                    color: isSelected ? Colours.palette.m3primaryContainer : "transparent"
                    Layout.fillWidth: true

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: Tokens.padding.small
                        anchors.rightMargin: Tokens.padding.small
                        spacing: Tokens.spacing.small

                        MaterialIcon {
                            text: platChoice.modelData.icon
                            color: platChoice.isSelected ? Colours.palette.m3onPrimaryContainer : Colours.palette.m3onSurfaceVariant
                            fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                        }

                        StyledText {
                            text: platChoice.modelData.label
                            font: Tokens.font.label.medium
                            color: platChoice.isSelected ? Colours.palette.m3onPrimaryContainer : Colours.palette.m3onSurface
                            Layout.fillWidth: true
                        }

                        MaterialIcon {
                            visible: platChoice.isSelected
                            text: "check"
                            color: Colours.palette.m3primary
                            fontStyle: Tokens.font.icon.builders.small.weight(Font.Normal).build()
                        }
                    }

                    StateLayer {
                        anchors.fill: parent
                        radius: Tokens.rounding.small
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            platformPopup.isOpen = false;
                            if (root.currentPlatform !== platChoice.modelData.id) {
                                root.platformChanged(platChoice.modelData.id);
                            }
                        }
                    }
                }
            }
        }
    }
}
