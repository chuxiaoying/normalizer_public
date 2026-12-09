class Base { int points; }
class Child extends Base {}
class Pair<T> {
    final T first;
    final T second;
    Pair(T first, T second) { this.first = first; this.second = second; }
}
class Entry {
    static int run(int basePoints, int childPoints) {
        Base base = new Base();
        base.points = basePoints;
        Child child = new Child();
        child.points = childPoints;
        var parentLast = new Pair<>(child, base);
        var parentFirst = new Pair<>(base, child);
        return parentLast.second.points - parentFirst.second.points;
    }
}
