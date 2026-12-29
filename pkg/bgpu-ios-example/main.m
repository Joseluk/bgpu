// The host owns the view and calls Blood on UIKit's main thread.
#import <UIKit/UIKit.h>
#import <Metal/Metal.h>
#import <QuartzCore/CAMetalLayer.h>
#include <stdio.h>
#include <stdlib.h>
#include "triangle.h"

@interface MetalView : UIView
@end
@implementation MetalView
+ (Class)layerClass { return CAMetalLayer.class; }
@end

@interface Scene : UIResponder <UIWindowSceneDelegate>
@property(strong, nonatomic) UIWindow *window;
@end

@implementation Scene
- (void)scene:(UIScene *)scene willConnectToSession:(UISceneSession *)session
      options:(UISceneConnectionOptions *)options {
    self.window = [[UIWindow alloc] initWithWindowScene:(UIWindowScene *)scene];
    UIViewController *controller = [UIViewController new];
    controller.view = [[MetalView alloc] initWithFrame:self.window.bounds];
    self.window.rootViewController = controller;
    [self.window makeKeyAndVisible];
}

- (void)sceneDidBecomeActive:(UIScene *)scene {
    UIView *view = self.window.rootViewController.view;
    UIView *plain = [UIView new];
    CALayer *layer = view.layer;
    CGSize size = view.bounds.size;
    uint32_t width = size.width * view.contentScaleFactor;
    uint32_t height = size.height * view.contentScaleFactor;
    id<MTLDevice> device = MTLCreateSystemDefaultDevice();
    if (!width || !height || !device) {
        fprintf(stderr, "Expected a visible view and a Metal device\n");
        exit(1);
    }
    uint32_t result = bgpu_ios_draw((uintptr_t)(__bridge void *)plain, (uintptr_t)(__bridge void *)view, width, height);
    int trap = blood_last_trap_code();
    if (trap || result || view.layer != layer || plain.layer.sublayers.count) {
        fprintf(stderr, "bgpu failed at step %u (trap %d)\n", result, trap);
        if (trap) fprintf(stderr, "%s\n", blood_last_trap_msg());
        exit(1);
    }
    printf("bgpu presented %ux%u on %s\n", width, height, device.name.UTF8String);
    fflush(stdout);
    if (getenv("BGPU_IOS_TEST")) exit(0);
}
@end

@interface App : UIResponder <UIApplicationDelegate>
@end
@implementation App
- (UISceneConfiguration *)application:(UIApplication *)application
    configurationForConnectingSceneSession:(UISceneSession *)session
                                    options:(UISceneConnectionOptions *)options {
    UISceneConfiguration *config = [[UISceneConfiguration alloc] initWithName:nil sessionRole:session.role];
    config.delegateClass = Scene.class;
    return config;
}
@end

int main(int argc, char **argv) {
    @autoreleasepool {
        return UIApplicationMain(argc, argv, nil, NSStringFromClass(App.class));
    }
}
