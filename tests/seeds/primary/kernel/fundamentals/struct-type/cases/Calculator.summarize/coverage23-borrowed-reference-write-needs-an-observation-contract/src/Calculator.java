class RefChild { int units; }
class RefParent { RefChild child; }
class Calculator {
    static int summarize(RefParent incoming) {
        incoming.child = new RefChild();
        return 17;
    }
}
