class A extends Exception {}
class B extends A {}

class Demo {
    static int run(int x) {
        try {
            throw new A();
        } catch (A | B e) {
            return 1;
        }
    }
}
