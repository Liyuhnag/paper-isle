import SwiftUI

/// Paper layers, the two halves of an open book, and the folded plane from the Mac icon.
struct Island: View {
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        Canvas { context, size in
            context.scaleBy(x: size.width / 340, y: size.height / 210)
            let ink = Color(red: 0.30, green: 0.23, blue: 0.65)
            let iris = Color(red: 0.48, green: 0.39, blue: 0.87)
            let lilac = Color(red: 0.76, green: 0.70, blue: 1)
            let paper = Color(red: 0.96, green: 0.95, blue: 1)
            let sky = scheme == .dark ? lilac.opacity(0.13) : lilac.opacity(0.18)
            func polygon(_ points: [(CGFloat, CGFloat)], _ fill: Color) {
                var path = Path()
                path.addLines(points.map { CGPoint(x: $0.0, y: $0.1) })
                path.closeSubpath()
                context.fill(path, with: .color(fill))
            }
            func oval(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat, _ fill: Color) {
                context.fill(Path(ellipseIn: CGRect(x: x, y: y, width: w, height: h)), with: .color(fill))
            }
            oval(68, 11, 204, 185, sky)
            oval(92, 30, 156, 148, sky)
            oval(113, 57, 49, 49, Color(red: 1, green: 0.78, blue: 0.52))
            oval(25, 181, 290, 15, iris.opacity(0.09))
            for side: CGFloat in [-1, 1] {
                func page(_ lift: CGFloat, _ width: CGFloat, _ color: Color) {
                    var path = Path()
                    path.move(to: CGPoint(x: 170, y: 144-lift))
                    path.addQuadCurve(to: CGPoint(x: 170+side*width, y: 128-lift),
                                      control: CGPoint(x: 170+side*55, y: 117-lift))
                    path.addLine(to: CGPoint(x: 170+side*(width+20), y: 177-lift))
                    path.addQuadCurve(to: CGPoint(x: 170, y: 190-lift),
                                      control: CGPoint(x: 170+side*62, y: 166-lift))
                    context.fill(path, with: .color(color))
                }
                page(0, 120, ink)
                page(4, 114, lilac)
                page(8, 113, paper)
                page(10, 110, lilac)
                page(13, 109, side < 0 ? .white : paper)
            }
            polygon([(61,115),(97,93),(115,96),(149,77),(182,97),(209,82),(272,115),
                     (205,119),(170,131),(128,119)], lilac)
            polygon([(62,115),(96,109),(139,117),(202,96),(221,101),(250,92),(279,115),
                     (219,117),(170,131),(112,117)], iris.opacity(0.82))
            polygon([(73,115),(102,97),(143,118),(184,120),(170,131),(133,119)], ink)
            polygon([(175,130),(216,113),(235,116),(257,104),(276,115),(220,119)], ink)
            for (x, y, h): (CGFloat, CGFloat, CGFloat) in [(88,110,20),(100,106,33),(112,110,20),(239,115,16),(250,111,26)] {
                polygon([(x-h/5,y),(x,y-h),(x+h/5,y)], ink)
            }
            for side: CGFloat in [-1, 1] {
                for line in 0..<3 {
                    let y = CGFloat(147 + 8*line)
                    var arc = Path()
                    arc.move(to: .init(x: 170+side*18, y: y))
                    arc.addQuadCurve(to: .init(x: 170+side*96, y: y-9),
                                     control: .init(x: 170+side*55, y: y-13))
                    context.stroke(arc, with: .color(lilac.opacity(0.65)), lineWidth: 1.6)
                }
            }
            var trail = Path()
            trail.move(to: .init(x: 41, y: 83))
            trail.addCurve(to: .init(x: 98, y: 48), control1: .init(x: 96, y: 84), control2: .init(x: 117, y: 29))
            trail.addCurve(to: .init(x: 203, y: 48), control1: .init(x: 76, y: 69), control2: .init(x: 171, y: 84))
            context.stroke(trail, with: .color(iris.opacity(0.64)), style: .init(lineWidth: 1.5, lineCap: .round, dash: [4,5]))
            polygon([(187,32),(259,8),(220,51)], lilac)
            polygon([(187,32),(220,51),(259,8),(232,66)], ink)
            polygon([(201,49),(242,82),(210,74)], iris)
            polygon([(201,49),(224,60),(259,8),(242,82)], Color(red: 0.61, green: 0.51, blue: 0.97))
            for (x, y): (CGFloat, CGFloat) in [(54,49),(281,80),(167,22)] {
                polygon([(x-5,y),(x-1,y-1),(x,y-6),(x+1,y-1),(x+5,y),(x+1,y+1),(x,y+6),(x-1,y+1)], iris)
            }
        }
        .aspectRatio(340.0 / 210, contentMode: .fit)
        .accessibilityHidden(true)
    }
}
