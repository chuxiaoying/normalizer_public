class NestedLoop {
    static int count(boolean extended) {
        int rows = extended ? 3 : 1;
        int columns = 2;
        int units = 0;
        for (var row = 0; row < rows; row++) {
            for (int column = 0; column < columns; column++) {
                units += 3;
            }
        }
        return units;
    }
}
