class Node { Node next; int value; }
class LocalCycle {
    static int readSelf(Node input, boolean local) {
        Node owned = new Node();
        Node selected = local ? owned : input;
        if (local) selected.next = owned;
        return 7;
    }
}
