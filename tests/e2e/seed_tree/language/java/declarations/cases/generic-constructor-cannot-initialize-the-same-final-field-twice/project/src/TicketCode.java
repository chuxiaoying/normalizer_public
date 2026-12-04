class Pair<X, Y> {
    final X first;
    final Y second;

    Pair(X first, Y second) {
        this.first = first;
        this.second = second;
        this.first = first;
    }
}

class TicketCode {
    static String readValid(int value) {
        Pair<String, String> pair = new Pair<String, String>("left", "right");
        return pair.first + pair.second;
    }
}
