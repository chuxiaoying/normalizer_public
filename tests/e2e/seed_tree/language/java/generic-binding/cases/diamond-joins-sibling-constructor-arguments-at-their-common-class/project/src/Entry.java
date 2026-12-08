class Base { int score; }
class Left extends Base {}
class Right extends Base {}
class Pair<T> {
  final T first;
  final T second;
  Pair(T first, T second) { this.first = first; this.second = second; }
}
class Entry {
  static int run(int x, int y) {
    var l = new Left();
    var r = new Right();
    l.score = x;
    r.score = y;
    var pair = new Pair<>(l, r);
    return pair.first.score + pair.second.score;
  }
}
