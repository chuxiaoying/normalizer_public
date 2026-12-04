class HelloWorld {
    static class Cell {
        final int value;
        Cell(int value) { this.value = value; }
    }
    static int addOne(int value) {
        Cell cell = new Cell(value + 1);
        return cell.value;
    }
}
