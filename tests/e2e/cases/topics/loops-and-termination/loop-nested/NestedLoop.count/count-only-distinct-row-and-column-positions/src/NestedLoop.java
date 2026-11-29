class NestedLoop {
    static int count(boolean wide) {
        int rows = wide ? 3 : 2;
        int columns = 4;
        int total = 0;
        for (int row = 0; row < rows; row++) {
            for (int column = 0; column < columns; column++) {
                if (row != column) total += 1;
            }
        }
        return total;
    }
}
