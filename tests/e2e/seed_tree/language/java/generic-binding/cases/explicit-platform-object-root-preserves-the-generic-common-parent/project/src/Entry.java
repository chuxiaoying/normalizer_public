class Object { int unrelated; }
class Base extends java.lang.Object { int points; }
class Left extends Base {}
class Right extends Base {}
class Pair<T> {
    final T first;
    final T second;
    Pair(T first, T second) { this.first = first; this.second = second; }
}
class Entry {
    static int run(int points) {
        Left first = new Left();
        first.points = points;
        Right second = new Right();
        second.points = points + 4;
        var pair = new Pair<>(first, second);
        return pair.second.points;
    }
}
