@Deprecated
class Box<T> { String label; }

class GenAnnotated {
    static int run(int x) {
        Box<Integer> box = new Box<Integer>();
        return x;
    }
}
