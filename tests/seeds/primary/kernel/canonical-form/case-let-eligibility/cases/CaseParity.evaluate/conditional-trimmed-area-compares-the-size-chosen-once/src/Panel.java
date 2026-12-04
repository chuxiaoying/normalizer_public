class Panel {
    static boolean fits(boolean usePanel, boolean expanded, int largeSide, int smallSide,
                        int margin, int inset, int fallbackArea, int targetArea) {
        int side = expanded ? largeSide : smallSide;
        int trimmedArea = (side + margin) * (side - inset);
        return (usePanel ? trimmedArea : fallbackArea) == targetArea;
    }
}
