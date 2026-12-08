class Left {}
class Right {}
class Pair<T> {
    final T first;
    final T second;
    Pair(T first, T second) { this.first = first; this.second = second; }
}
class Entry {
    static int select(Left item, int points) { return points + 1; }
    static int select(Object item, int points) { return points + 2; }
    static int run(int points) {
        var pair = new Pair<>(new Left(), new Right());
        return select(pair.first, points);
    }
}
