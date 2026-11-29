using System.Buffers.Binary;
using System.IO;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace ClipboardPlugin;

internal static class ImagePreview
{
    private const long PixelLimit=16_000_000;
    private static void Validate(int w,int h)
    {
        if(w<1||h<1||(long)w*h>PixelLimit||w>8192||h>8192)throw new InvalidDataException("Image preview size limit.");
    }
    internal static BitmapSource Decode(ClipPart part)
    {
        byte[] b=part.Data;
        if(part.Format=="png")
        {
            if(b.Length<33||!b.AsSpan(0,8).SequenceEqual(new byte[]{137,80,78,71,13,10,26,10})||
                !b.AsSpan(12,4).SequenceEqual("IHDR"u8))throw new InvalidDataException("PNG header.");
            int w=BinaryPrimitives.ReadInt32BigEndian(b.AsSpan(16,4)),h=BinaryPrimitives.ReadInt32BigEndian(b.AsSpan(20,4));Validate(w,h);
            using var stream=new MemoryStream(b,false);
            var decoder=new PngBitmapDecoder(stream,BitmapCreateOptions.PreservePixelFormat,BitmapCacheOption.OnLoad);
            var frame=decoder.Frames[0];Validate(frame.PixelWidth,frame.PixelHeight);frame.Freeze();return frame;
        }
        if(part.Format is not ("dib" or "dibv5")||b.Length<40)throw new InvalidDataException("DIB header.");
        int I(int offset)=>BinaryPrimitives.ReadInt32LittleEndian(b.AsSpan(offset,4));
        int header=I(0),width=I(4),signedHeight=I(8),height=Math.Abs(signedHeight);
        Validate(width,height);
        int depth=BinaryPrimitives.ReadUInt16LittleEndian(b.AsSpan(14,2)),compression=I(16);
        if(header is not (40 or 108 or 124)||header>b.Length||BinaryPrimitives.ReadUInt16LittleEndian(b.AsSpan(12,2))!=1||
            depth is not (24 or 32)||compression!=0||I(32)!=0)throw new InvalidDataException("Unsupported DIB layout.");
        // Only ordinary uncompressed RGB DIBs; refuse color-profile or mask layouts.
        if(header==124&&(I(112)!=0||I(116)!=0))throw new InvalidDataException("Embedded DIB profile.");
        int stride=checked(((width*depth+31)/32)*4),length=checked(stride*height);
        if(length>b.Length-header)throw new InvalidDataException("Truncated DIB.");
        var pixels=new byte[length];
        for(int y=0;y<height;y++)Buffer.BlockCopy(b,header+(signedHeight>0?height-1-y:y)*stride,pixels,y*stride,stride);
        var result=BitmapSource.Create(width,height,96,96,depth==24?PixelFormats.Bgr24:PixelFormats.Bgr32,null,pixels,stride);
        result.Freeze();return result;
    }
}
