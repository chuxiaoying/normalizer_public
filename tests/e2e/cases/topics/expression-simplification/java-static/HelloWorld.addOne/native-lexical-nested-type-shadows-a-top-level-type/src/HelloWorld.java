class Cell {
    int value;
    Cell(int value) { this.value = value + 10; }
}
class HelloWorld {
    static class Cell {
        int value;
        Cell(int value) { this.value = value + 2; }
    }
    static int addOne(int value) {
        var cell = new Cell(value);
        return cell.value;
    }
}
