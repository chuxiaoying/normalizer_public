import normalizer.intrinsics.N;
class Profile { int score; }
class ProfileService {
    @N.External private final ProfileClient client;
    ProfileService(ProfileClient client) { this.client = client; }
    int load(Profile selected, Object candidate) {
        if (selected == candidate) client.note(4);
        return 0;
    }
}
class ProfileClient { native void note(int code); }
class Beans { static final ProfileService ENTRY = new ProfileService(new ProfileClient()); }
